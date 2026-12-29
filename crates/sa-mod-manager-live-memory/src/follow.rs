//! A value followed through several files, as a search follows one in a running game: it was 500 in this save and
//! 900 in that one, so only few places can be where it is kept.

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use crate::scan::{Check, Condition};
use sa_mod_manager_byte_editing::values::{Endian, NumberKind};

/// The kinds that are tried when none is named, the most usual first.
const KINDS: [NumberKind; 8] = [NumberKind::I32, NumberKind::U32, NumberKind::F32, NumberKind::I16, NumberKind::U16, NumberKind::U8, NumberKind::I64, NumberKind::F64];
/// Money is often kept in cents, and lengths and times in thousandths.
const FACTORS: [u32; 4] = [1, 100, 10, 1000];
/// So many places are gathered, and the best of them given.
const MOST_GATHERED: usize = 1 << 20;
/// So much on both sides of a value tells whether two places in different files are the same one.
const AROUND: usize = 64;
/// This share of what stands around has to be alike. In saves of one game it is about three quarters for the same
/// place, and hardly anything for another.
const ALIKE: f64 = 0.6;
/// Zeros are everywhere, so it takes so many other bytes that are alike.
const FEWEST_ALIKE: usize = 8;
/// A number that stands at more places than this in one file is too common to be told by what is around it.
const MOST_COMMON: usize = 500;

/// A place where every file has what was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Followed
{
    /// Where it is in the first file.
    pub at: u64,
    /// Where it is in each file. Parts of a save can be of different length, and move what stands behind them.
    pub places: Vec<u64>,
    /// The files are not equally long, and it is as far from the end in each instead of from the beginning.
    pub is_from_end: bool,
    pub kind: NumberKind,
    pub endian: Endian,
    /// It is kept so many times as large.
    pub factor: u32,
    /// What stands there in each file.
    pub values: Vec<String>,
}

/// Find the places where the first of the `files` has what the first of the `wishes` says, the second what the second
/// says, and so on. A wish is a number or a condition as [`Condition::parse`] reads it; what is said of a file is
/// compared with the one before it. Without `only`, every usual kind of number is tried.
///
/// # Errors
/// When there are too few files, or a wish cannot be read.
pub fn follow(files: &[&[u8]], wishes: &[&str], only: Option<(NumberKind, Endian)>, limit: usize) -> Result<Vec<Followed>, String>
{
    if files.len() < 2 || files.len() != wishes.len()
    {
        return Err("it takes two files or more, and what the value is in each".to_string());
    }
    let conditions: Vec<Condition> = wishes.iter().map(|wish| return Condition::parse(NumberKind::F64, wish).map_err(|why| return format!("`{wish}`: {why}"))).collect::<Result<_, _>>()?;
    if conditions.first().is_some_and(Condition::needs_earlier)
    {
        return Err("the first file has none before it to be compared with; say the value it has, or `unknown`".to_string());
    }
    if conditions.iter().all(|condition| return *condition == Condition::Unknown)
    {
        return Err("nothing is known about the value; say what it is in one of the files, or whether it went up or down".to_string());
    }
    let search = Search { files, wishes, conditions: &conditions };
    for may_move in [false, true]
    {
        for factor in FACTORS
        {
            let mut found = if may_move { search.where_it_moved(only, factor) } else { search.at_one_place(only, factor) };
            if !found.is_empty()
            {
                found.truncate(limit);
                return Ok(found);
            }
        }
    }
    return Ok(Vec::new());
}

fn kinds_for(only: Option<(NumberKind, Endian)>) -> Vec<(NumberKind, Endian)>
{
    return match only
    {
        Some(only) => vec![only],
        None => [Endian::Little, Endian::Big].into_iter().flat_map(|endian| return KINDS.map(|kind| return (kind, endian))).filter(|(kind, endian)| return kind.length() > 1 || *endian == Endian::Little).collect(),
    };
}

/// How much alike the surroundings of two places are, from 0 to 1. Nothing when there is too little to say.
fn likeness(one: &[u8], at: usize, other: &[u8], there: usize, length: usize) -> f64
{
    let around = (0..AROUND).map(|away| return away.saturating_add(length)).map(|after| return (at.checked_add(after), there.checked_add(after)));
    let before = (1..=AROUND).map(|away| return (at.checked_sub(away), there.checked_sub(away)));
    let (mut alike, mut all, mut told) = (0.0, 0.0, 0_usize);
    for (own, theirs) in around.chain(before)
    {
        let pair = own.and_then(|own| return one.get(own)).zip(theirs.and_then(|theirs| return other.get(theirs)));
        let Some((own, theirs)) = pair else
        {
            continue;
        };
        let weight = if *own == 0 && *theirs == 0 { 0.25 } else { 1.0 };
        all += weight;
        if own == theirs
        {
            alike += weight;
            told = told.saturating_add(usize::from(*own != 0));
        }
    }
    return if told < FEWEST_ALIKE || all < 1.0 { 0.0 } else { alike / all };
}

struct Search<'given>
{
    files: &'given [&'given [u8]],
    wishes: &'given [&'given str],
    /// As they are when the numbers in them are read as real ones.
    conditions: &'given [Condition],
}

impl Search<'_>
{
    /// Where the value stands at the same place in every file.
    fn at_one_place(&self, only: Option<(NumberKind, Endian)>, factor: u32) -> Vec<Followed>
    {
        let shortest = self.files.iter().map(|file| return file.len()).min().unwrap_or(0);
        let ends_differ = self.files.iter().any(|file| return file.len() != shortest);
        let mut found: Vec<Followed> = Vec::new();
        for (kind, endian) in kinds_for(only)
        {
            // A number with a point is none for whole kinds, unless it is kept many times as large.
            let Some(checks) = self.checks(kind, factor) else
            {
                continue;
            };
            for is_from_end in [false, true].into_iter().take(if ends_differ { 2 } else { 1 })
            {
                for index in 0..=shortest.checked_sub(kind.length()).map_or(0, |last| return last)
                {
                    if found.len() >= MOST_GATHERED
                    {
                        break;
                    }
                    let begin = |file: &[u8]| return if is_from_end { file.len().saturating_sub(shortest).saturating_add(index) } else { index };
                    let place = Place { kind, endian };
                    if self.fits(&place, &checks, &begin)
                    {
                        let values = self.files.iter().map(|file| return place.shown(file, begin(file))).collect();
                        let places: Vec<u64> = self.files.iter().map(|file| return u64::try_from(begin(file)).unwrap_or(0)).collect();
                        found.push(Followed { at: places.first().copied().unwrap_or(0), places, is_from_end, kind, endian, factor, values });
                    }
                }
            }
        }
        return best_first(found);
    }

    /// Where the value stands somewhere else in each file, with the same around it. That takes the value itself: whether
    /// it went up can only be told at a place that is known in both.
    fn where_it_moved(&self, only: Option<(NumberKind, Endian)>, factor: u32) -> Vec<Followed>
    {
        if !self.conditions.iter().all(|condition| return matches!(condition, Condition::Is(_)))
        {
            return Vec::new();
        }
        let mut found = Vec::new();
        for (kind, endian) in kinds_for(only).into_iter().filter(|(kind, _)| return kind.length() > 1)
        {
            let place = Place { kind, endian };
            let Some(checks) = self.checks(kind, factor) else
            {
                continue;
            };
            let standing: Option<Vec<Vec<usize>>> = self.files.iter().zip(&checks).map(|(file, check)| return place.all_that_fit(file, check)).collect();
            let Some((first, rest)) = standing.as_deref().and_then(<[Vec<usize>]>::split_first) else
            {
                continue;
            };
            for at in first
            {
                let there: Option<Vec<usize>> = self.files.iter().skip(1).zip(rest).map(|(file, places)| return self.same_place(*at, file, places, kind.length())).collect();
                let Some(there) = there else
                {
                    continue;
                };
                let places: Vec<usize> = std::iter::once(*at).chain(there).collect();
                let wide = |place: &usize| return u64::try_from(*place).unwrap_or(0);
                let values = self.files.iter().zip(&places).map(|(file, at)| return place.shown(file, *at)).collect();
                found.push(Followed { at: wide(at), places: places.iter().map(wide).collect(), is_from_end: false, kind, endian, factor, values });
            }
        }
        return best_first(found);
    }

    /// Which of the `places` in another file is the one at `at` in the first.
    fn same_place(&self, at: usize, file: &[u8], places: &[usize], length: usize) -> Option<usize>
    {
        let first = self.files.first()?;
        let scored = places.iter().map(|there| return (likeness(first, at, file, *there, length), *there)).filter(|(score, _)| return *score >= ALIKE);
        // A save that keeps two copies of a part has two places that are equally alike, and the nearer one is meant.
        return scored.max_by(|(one, here), (other, there)| return one.total_cmp(other).then(there.abs_diff(at).cmp(&here.abs_diff(at)))).map(|(_, there)| return there);
    }

    fn checks(&self, kind: NumberKind, factor: u32) -> Option<Vec<Check>>
    {
        let pairs = self.wishes.iter().zip(self.conditions);
        return pairs.map(|(wish, condition)| {
            let own = if factor == 1 { Condition::parse(kind, wish).ok()? } else { condition.times(kind, factor) };
            return Check::new(kind, &own).ok();
        }).collect();
    }

    fn fits(&self, place: &Place, checks: &[Check], begin: &dyn Fn(&[u8]) -> usize) -> bool
    {
        let mut before = [0; 8];
        for (file, check) in self.files.iter().zip(checks)
        {
            let Some(now) = place.value(file, begin(file)).filter(|now| return place.is_sensible(*now)) else
            {
                return false;
            };
            if !check.holds(now, before)
            {
                return false;
            }
            before = now;
        }
        return true;
    }
}

struct Place
{
    kind: NumberKind,
    endian: Endian,
}

impl Place
{
    /// The bytes of the number with the lowest first, and zeros behind them.
    fn value(&self, file: &[u8], at: usize) -> Option<[u8; 8]>
    {
        let own = file.get(at..at.checked_add(self.kind.length())?)?;
        let mut eight = [0; 8];
        let into = eight.iter_mut();
        match self.endian
        {
            Endian::Little => into.zip(own).for_each(|(into, byte)| *into = *byte),
            Endian::Big => into.zip(own.iter().rev()).for_each(|(into, byte)| *into = *byte),
        }
        return Some(eight);
    }

    /// Every place in a file whose value fits. Nothing when there is none, or when it is too common to be told apart.
    fn all_that_fit(&self, file: &[u8], check: &Check) -> Option<Vec<usize>>
    {
        let last = file.len().checked_sub(self.kind.length())?;
        let fits = |at: &usize| return self.value(file, *at).is_some_and(|value| return value != [0; 8] && self.is_sensible(value) && check.holds(value, value));
        let places: Vec<usize> = (0..=last).filter(fits).take(MOST_COMMON.saturating_add(1)).collect();
        return (1..=MOST_COMMON).contains(&places.len()).then_some(places);
    }

    /// Any bytes are a real number, but hardly any are one that a game would keep.
    fn is_sensible(&self, value: [u8; 8]) -> bool
    {
        let size = match self.kind
        {
            NumberKind::F32 => value.first_chunk().map(|bytes| return f64::from(f32::from_le_bytes(*bytes)).abs()),
            NumberKind::F64 => Some(f64::from_le_bytes(value).abs()),
            _ => return true,
        };
        return size.is_some_and(|size| return size == 0.0 || (1e-6..1e12).contains(&size));
    }

    fn shown(&self, file: &[u8], at: usize) -> String
    {
        let bytes = file.get(at..).unwrap_or_default();
        return self.kind.decode(bytes, self.endian).map(|number| return number.to_string()).unwrap_or_default();
    }
}

/// Without those that say the same: a number of four bytes that is small is one of two bytes and one of one byte as well.
fn best_first(found: Vec<Followed>) -> Vec<Followed>
{
    let mut seen = std::collections::HashSet::new();
    let mut kept: Vec<Followed> = found.into_iter().filter(|one| {
        let length = u64::try_from(one.kind.length()).unwrap_or(0);
        let lowest = if one.endian == Endian::Big { one.at.saturating_add(length).saturating_sub(1) } else { one.at };
        return seen.insert((lowest, one.kind.is_real(), one.endian == Endian::Big, one.is_from_end));
    }).collect();
    // Games keep a number at a multiple of its length, and with its lowest byte first.
    let is_odd = |one: &Followed| return one.at.checked_rem(u64::try_from(one.kind.length()).unwrap_or(1)) != Some(0);
    kept.sort_by_key(|one| return (is_odd(one), one.endian == Endian::Big, one.is_from_end, KINDS.iter().position(|kind| return *kind == one.kind), one.at));
    return kept;
}
