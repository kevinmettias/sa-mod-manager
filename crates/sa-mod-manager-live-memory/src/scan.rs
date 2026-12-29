//! Finding where a program keeps a number: look for its value, change it in the program,
//! and look again among what was found, until few places are left. When the value is not
//! known, everything is remembered and only what changed as expected is kept.

mod comparison;
pub mod group;
mod storage;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

pub use self::comparison::{Check, Condition, Wanted};

use self::comparison::{Test, with_test};
use self::storage::{Block, Found};
use crate::space::{Region, Space};
use sa_mod_manager_byte_editing::search::{BytePattern, Query};
use sa_mod_manager_byte_editing::source::ByteSource as _;
use sa_mod_manager_byte_editing::values::NumberKind;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Read at once.
const WINDOW: u64 = 1 << 22;
/// Places closer together than this are read together.
const PAGE: u64 = 0x1000;
/// More places than this are of no use to anybody, and cost more to keep than the memory they are in.
const MOST_LISTED: usize = 20_000_000;

/// What is looked for in the whole scan. It stays the same from the first look to the last.
#[derive(Clone, Debug, PartialEq)]
pub enum Sought
{
    Number(NumberKind),
    /// A text or a row of bytes, which can only be looked for as it is.
    Pattern(BytePattern),
}

/// Where to look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Area
{
    pub range: Range<u64>,
    pub is_only_writable: bool,
    /// Files that the program has in its memory are large, and seldom hold what is sought.
    pub has_mapped: bool,
    /// Only at multiples of this. Programs put a number at a multiple of its length.
    pub alignment: Option<u64>,
}

impl Default for Area
{
    fn default() -> Self
    {
        return Self { range: 0..u64::MAX, is_only_writable: true, has_mapped: false, alignment: None };
    }
}

/// One place that is left, with what stood there at the last look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate
{
    pub at: u64,
    /// The bytes of the number, the rest nothing. For a pattern there are none.
    pub before: [u8; 8],
    /// The same at the first look of the search.
    pub first: [u8; 8],
}

/// What a look compares a value with that changed, rose or stayed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Against
{
    /// The look before it.
    #[default]
    Last,
    /// The first look of the search.
    First,
}

/// A search that is under way.
#[derive(Clone, Debug)]
pub struct Scan
{
    sought: Sought,
    alignment: u64,
    found: Found,
    /// What was left before each of the last steps, the newest at the end.
    earlier: Vec<Found>,
}

/// So many steps can be taken back, as long as they do not take more room than this together.
const MOST_EARLIER: usize = 10;
const MOST_EARLIER_BYTES: usize = 1 << 30;

/// To stop a scan from outside, and to see how far it is.
#[derive(Debug, Default)]
pub struct Progress
{
    pub is_cancelled: AtomicBool,
    pub done: AtomicUsize,
    pub total: AtomicUsize,
}

impl Scan
{
    /// Look for the first time.
    ///
    /// # Errors
    /// When the condition needs an earlier look, or the scan was stopped.
    pub fn first(space: &dyn Space, sought: Sought, condition: &Condition, area: &Area, progress: &Progress) -> Result<Self, String>
    {
        let length = match &sought
        {
            Sought::Number(kind) => kind.length(),
            Sought::Pattern(pattern) => pattern.length(),
        };
        let usual = if matches!(sought, Sought::Number(_)) { u64::try_from(length).unwrap_or(1) } else { 1 };
        let alignment = area.alignment.unwrap_or(usual).max(1);
        let windows = windows(space, area, length);
        if let (Condition::Unknown, Sought::Number(_)) = (condition, &sought)
        {
            let blocks = in_parallel(&windows, progress, |range| {
                let bytes = space.bytes(range.start, usize::try_from(range.end.saturating_sub(range.start)).ok()?)?;
                return Some(vec![Block { at: range.start, bytes }]);
            })?;
            return Ok(Self { sought, alignment, found: Found::Everything(blocks), earlier: Vec::new() });
        }
        if condition.needs_earlier()
        {
            return Err("a first look has nothing to compare with; look for a value, or for an unknown one".to_string());
        }
        let test = match &sought
        {
            Sought::Number(kind) => Some(Test::of(*kind, condition)?),
            Sought::Pattern(_) => None,
        };
        let query = if let Sought::Pattern(pattern) = &sought { Some(Query::Pattern(pattern.clone())) } else { None };
        let listed = in_parallel(&windows, progress, |range| {
            // The next window begins where this one ends, so a number may reach over the end.
            let own = usize::try_from(range.end.saturating_sub(range.start)).ok()?;
            let over = length.saturating_sub(1);
            let bytes = space.bytes(range.start, own.saturating_add(over)).or_else(|| return space.bytes(range.start, own))?;
            return Some(match (&test, &query)
            {
                (Some(test), _) => with_test(test, &bytes, None, range.start, alignment, own),
                (_, Some(query)) => pattern_places(query, &bytes, range.start, alignment, own),
                _ => Vec::new(),
            });
        })?;
        check_count(&listed)?;
        return Ok(Self { sought, alignment, found: Found::Listed(listed), earlier: Vec::new() });
    }

    /// Look again, and keep the places where `condition` holds.
    ///
    /// # Errors
    /// When the scan was stopped. What was found before is still there then.
    pub fn again(&mut self, space: &dyn Space, condition: &Condition, against: Against, progress: &Progress) -> Result<(), String>
    {
        if *condition == Condition::Unknown
        {
            return Err("only a first look can be for an unknown value".to_string());
        }
        let listed = match (&self.sought, &self.found)
        {
            (Sought::Number(kind), Found::Everything(blocks)) => {
                let test = Test::of(*kind, condition)?;
                in_parallel(blocks, progress, |block| {
                    let now = space.bytes(block.at, block.bytes.len())?;
                    return Some(with_test(&test, &now, Some(&block.bytes), block.at, self.alignment, now.len()));
                })?
            }
            (Sought::Number(kind), Found::Listed(places)) => {
                let test = Test::of(*kind, condition)?;
                let runs = runs_of(places, kind.length());
                in_parallel(&runs, progress, |run| {
                    return Some(kept(space, run, &test, against));
                })?
            }
            (Sought::Pattern(pattern), Found::Listed(places)) => {
                let runs: Vec<&[Candidate]> = places.chunks(1024).collect();
                in_parallel(&runs, progress, |run| {
                    let holds = |place: &&Candidate| return space.bytes(place.at, pattern.length()).is_some_and(|bytes| return pattern.matches(&bytes));
                    return Some(run.iter().filter(holds).copied().collect());
                })?
            }
            (Sought::Pattern(_), Found::Everything(_)) => return Err("a pattern is never unknown".to_string()),
        };
        check_count(&listed)?;
        self.earlier.push(std::mem::replace(&mut self.found, Found::Listed(listed)));
        let mut room = 0_usize;
        let fits = self.earlier.iter().rev().take(MOST_EARLIER).take_while(|found| {
            room = room.saturating_add(found.room());
            return room <= MOST_EARLIER_BYTES;
        });
        let too_many = self.earlier.len().saturating_sub(fits.count());
        self.earlier.drain(..too_many);
        return Ok(());
    }

    /// Take the last step back, as when the wrong button was pressed. `false` when there is none to take back.
    pub fn back(&mut self) -> bool
    {
        let earlier = self.earlier.pop();
        let is_there = earlier.is_some();
        self.found = earlier.unwrap_or_else(|| return std::mem::replace(&mut self.found, Found::Listed(Vec::new())));
        return is_there;
    }

    /// How many steps can be taken back.
    #[must_use]
    pub fn steps_back(&self) -> usize
    {
        return self.earlier.len();
    }

    #[must_use]
    pub fn sought(&self) -> &Sought
    {
        return &self.sought;
    }

    /// How many places are left.
    #[must_use]
    pub fn count(&self) -> u64
    {
        return match &self.found
        {
            Found::Listed(places) => u64::try_from(places.len()).unwrap_or(u64::MAX),
            Found::Everything(blocks) => {
                let length = |block: &Block| return block.bytes.end().checked_div(self.alignment).unwrap_or(0);
                blocks.iter().map(length).fold(0, u64::saturating_add)
            }
        };
    }

    /// The first places that are left. None while every place is.
    #[must_use]
    pub fn places(&self, most: usize) -> &[Candidate]
    {
        return match &self.found
        {
            Found::Listed(places) => places.get(..most.min(places.len())).unwrap_or_default(),
            Found::Everything(_) => &[],
        };
    }

    /// Whether so far every place is kept, as after a look for an unknown value.
    #[must_use]
    pub fn is_everything(&self) -> bool
    {
        return matches!(self.found, Found::Everything(_));
    }
}

fn check_count(places: &[Candidate]) -> Result<(), String>
{
    return if places.len() > MOST_LISTED { Err(format!("{} places have that value; look for one that is less common", places.len())) } else { Ok(()) };
}

/// The stretches to look through, none larger than what is read at once.
fn windows(space: &dyn Space, area: &Area, length: usize) -> Vec<Range<u64>>
{
    let is_wanted = |region: &Region| return (region.is_writable || !area.is_only_writable) && (area.has_mapped || !region.is_mapped);
    let mut windows = Vec::new();
    for region in space.regions().iter().filter(|region| return is_wanted(region))
    {
        let end = region.end().min(area.range.end);
        let mut at = region.at.max(area.range.start);
        while at < end && end.saturating_sub(at) >= u64::try_from(length).unwrap_or(u64::MAX)
        {
            let next = at.saturating_add(WINDOW).min(end);
            windows.push(at..next);
            at = next;
        }
    }
    return windows;
}

fn pattern_places(query: &Query, bytes: &[u8], at: u64, alignment: u64, own: usize) -> Vec<Candidate>
{
    let mut places = Vec::new();
    let mut from = 0;
    while let Some(index) = query.first_in(bytes, from).filter(|index| return *index < own)
    {
        let place = at.saturating_add(u64::try_from(index).unwrap_or(u64::MAX));
        if place.checked_rem(alignment) == Some(0)
        {
            places.push(Candidate { at: place, before: [0; 8], first: [0; 8] });
        }
        from = index.saturating_add(1);
    }
    return places;
}

/// The places cut into groups that are read at once.
fn runs_of(places: &[Candidate], length: usize) -> Vec<&[Candidate]>
{
    let length = u64::try_from(length).unwrap_or(8);
    let mut runs = Vec::new();
    let mut rest = places;
    while let Some(first) = rest.first()
    {
        let mut last = first.at;
        let count = rest
            .iter()
            .take_while(|place| {
                let is_near = place.at.saturating_sub(last) <= PAGE && place.at.saturating_sub(first.at) <= WINDOW.saturating_sub(length);
                last = place.at;
                return is_near;
            })
            .count();
        let (run, left) = rest.split_at(count.max(1).min(rest.len()));
        runs.push(run);
        rest = left;
    }
    return runs;
}

fn kept(space: &dyn Space, run: &[Candidate], test: &Test, against: Against) -> Vec<Candidate>
{
    let (Some(first), Some(last)) = (run.first(), run.last()) else
    {
        return Vec::new();
    };
    let length = test.length();
    let whole = usize::try_from(last.at.saturating_sub(first.at)).unwrap_or(usize::MAX).saturating_add(length);
    let bytes = space.bytes(first.at, whole);
    let now = |place: &Candidate| {
        let from = usize::try_from(place.at.saturating_sub(first.at)).ok()?;
        let mut eight = [0_u8; 8];
        let into = eight.get_mut(..length)?;
        match &bytes
        {
            Some(bytes) => into.copy_from_slice(bytes.get(from..from.checked_add(length)?)?),
            // A page between them may be gone, so each is tried for itself.
            None => return space.read(place.at, into).then_some(eight),
        }
        return Some(eight);
    };
    let keep = |place: &Candidate| {
        let now = now(place)?;
        let earlier = if against == Against::First { place.first } else { place.before };
        return test.holds(now, earlier).then_some(Candidate { at: place.at, before: now, first: place.first });
    };
    return run.iter().filter_map(keep).collect();
}

/// Do `work` for every item on as many threads as there are processors, and put the answers together in the order of the items.
fn in_parallel<Item: Sync, Answer: Send>(items: &[Item], progress: &Progress, work: impl Fn(&Item) -> Option<Vec<Answer>> + Sync) -> Result<Vec<Answer>, String>
{
    progress.total.store(items.len(), Ordering::Relaxed);
    progress.done.store(0, Ordering::Relaxed);
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(4, std::num::NonZero::get).min(items.len()).clamp(1, 16);
    let mut answers: Vec<(usize, Vec<Answer>)> = std::thread::scope(|scope| {
        let run = || {
            let mut own = Vec::new();
            while !progress.is_cancelled.load(Ordering::Relaxed)
            {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(index) else
                {
                    break;
                };
                own.extend(work(item).map(|found| return (index, found)));
                progress.done.fetch_add(1, Ordering::Relaxed);
            }
            return own;
        };
        let handles: Vec<_> = (0..workers).map(|_| return scope.spawn(run)).collect();
        return handles.into_iter().filter_map(|handle| return handle.join().ok()).flatten().collect();
    });
    if progress.is_cancelled.load(Ordering::Relaxed)
    {
        return Err("the scan was stopped".to_string());
    }
    answers.sort_by_key(|(index, _)| return *index);
    return Ok(answers.into_iter().flat_map(|(_, found)| return found).collect());
}
