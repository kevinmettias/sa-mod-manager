//! Several values that lie close together, as the health, the armour and the money of a player do in one
//! structure. Together they are rare, even where each of them alone is found a thousand times, so one look is
//! often enough.

use super::comparison::{Test, with_test};
use super::{Area, Condition, Progress, in_parallel, windows};
use crate::space::Space;
use sa_mod_manager_byte_editing::values::NumberKind;
use std::ops::Range;

/// More places of the rarest value than this in one window, and all of them are too common to tell anything.
const MOST_ANCHORS: usize = 50_000;
const MOST_FOUND: usize = 10_000;
const MOST_MEMBERS: usize = 16;
/// Structures of games are seldom larger.
pub const MOST_WITHIN: u64 = 0x1_0000;

/// One of the values, as `i32:100` or `f32:0.5..1`.
#[derive(Clone, Debug, PartialEq)]
pub struct Member
{
    pub kind: NumberKind,
    pub condition: Condition,
}

impl Member
{
    /// # Errors
    /// When there is no kind before the `:`, or no value of it behind.
    pub fn parse(text: &str) -> Result<Self, String>
    {
        let (kind, value) = text.split_once(':').ok_or_else(|| return format!("`{text}` has no kind; write i32:{text} or f32:{text}"))?;
        let kind = NumberKind::from_id(kind).ok_or_else(|| return format!("`{kind}` is no kind of number; i32 and f32 are the usual ones"))?;
        let condition = Condition::parse(kind, value)?;
        if condition.needs_earlier() || condition == Condition::Unknown
        {
            return Err(format!("`{text}` says nothing about the value itself"));
        }
        return Ok(Self { kind, condition });
    }
}

/// Where all of them stand together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group
{
    /// The place of each, in the order in which they were asked for.
    pub places: Vec<u64>,
}

impl Group
{
    /// The first place of the group.
    #[must_use]
    pub fn at(&self) -> u64
    {
        return self.places.iter().copied().min().unwrap_or(0);
    }
}

/// Look for places where all of `members` stand in `within` bytes, in whatever order.
///
/// # Errors
/// When there are too few values or too common ones, or the search was stopped.
pub fn find_group(space: &dyn Space, members: &[Member], within: u64, area: &Area, progress: &Progress) -> Result<Vec<Group>, String>
{
    if !(2..=MOST_MEMBERS).contains(&members.len())
    {
        return Err(format!("name 2 to {MOST_MEMBERS} values that lie close together"));
    }
    if !(8..=MOST_WITHIN).contains(&within)
    {
        return Err(format!("{within} bytes is no size for a group; 8 to {MOST_WITHIN} are"));
    }
    let tests: Vec<(Test, u64)> = members.iter().map(|member| {
        let length = u64::try_from(member.kind.length()).unwrap_or(8);
        return Test::of(member.kind, &member.condition).map(|test| return (test, area.alignment.unwrap_or(length).max(1)));
    }).collect::<Result<_, _>>()?;
    let windows = windows(space, area, 8);
    let found = in_parallel(&windows, progress, |own| {
        // What belongs to a value of this window can stand before or behind it.
        let around = own.start.saturating_sub(within)..own.end.saturating_add(within);
        let (start, bytes) = [around, own.start..own.end.saturating_add(within), own.start.saturating_sub(within)..own.end, own.clone()]
            .into_iter()
            .find_map(|range| return Some((range.start, space.bytes(range.start, usize::try_from(range.end.saturating_sub(range.start)).ok()?)?)))?;
        let places: Vec<Vec<u64>> = tests.iter().map(|(test, alignment)| {
            return with_test(test, &bytes, None, start, *alignment, bytes.len()).into_iter().map(|place| return place.at).collect();
        }).collect();
        return Some(groups_in(&places, own, within));
    })?;
    if found.iter().any(Option::is_none)
    {
        return Err("these values stand nearly everywhere; name one that is less common, or a smaller group".to_string());
    }
    let mut found: Vec<Group> = found.into_iter().flatten().collect();
    found.truncate(MOST_FOUND);
    return Ok(found);
}

/// The groups whose rarest value stands in `own`. One that is nothing says that there are too many.
fn groups_in(places: &[Vec<u64>], own: &Range<u64>, within: u64) -> Vec<Option<Group>>
{
    let rarest = places.iter().enumerate().min_by_key(|(_, places)| return places.len()).map(|(index, _)| return index);
    let Some((rarest, anchors)) = rarest.and_then(|index| return Some((index, places.get(index)?))) else
    {
        return Vec::new();
    };
    if anchors.len() > MOST_ANCHORS
    {
        return vec![None];
    }
    let mut found: Vec<Option<Group>> = Vec::new();
    for anchor in anchors.iter().filter(|anchor| return own.contains(anchor))
    {
        // The group can begin at any of the values before the anchor. The closest one that works is taken.
        let near = |places: &Vec<u64>| {
            let from = places.partition_point(|place| return place.saturating_add(within) <= *anchor);
            let to = places.partition_point(|place| return place <= anchor);
            return places.get(from..to).unwrap_or_default().to_vec();
        };
        let mut begins: Vec<u64> = places.iter().flat_map(near).chain([*anchor]).collect();
        begins.sort_unstable();
        begins.dedup();
        found.extend(begins.into_iter().rev().find_map(|begin| return group_from(places, rarest, *anchor, begin..begin.saturating_add(within))).map(Some));
    }
    found.dedup();
    return found;
}

/// One place for each value in `range`, none of them twice.
fn group_from(places: &[Vec<u64>], rarest: usize, anchor: u64, range: Range<u64>) -> Option<Group>
{
    let mut taken = vec![anchor];
    let mut group = Vec::with_capacity(places.len());
    for (index, own) in places.iter().enumerate()
    {
        if index == rarest
        {
            group.push(anchor);
            continue;
        }
        let from = own.partition_point(|place| return *place < range.start);
        let place = own.iter().skip(from).take_while(|place| return **place < range.end).find(|place| return !taken.contains(place))?;
        taken.push(*place);
        group.push(*place);
    }
    return Some(Group { places: group });
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::made_up::MadeUp;
    use sa_mod_manager_machine_code::Width;

    const HEAP: u64 = 0x100_0000;

    fn members(texts: &[&str]) -> Vec<Member>
    {
        return texts.iter().map(|text| return Member::parse(text).expect("a value")).collect();
    }

    fn found(game: &MadeUp, texts: &[&str], within: u64) -> Vec<Vec<u64>>
    {
        let found = find_group(game, &members(texts), within, &Area::default(), &Progress::default()).expect("a search");
        return found.into_iter().map(|group| return group.places.iter().map(|at| return at - HEAP).collect()).collect();
    }

    /// Health 100, armour 50 as a real number and money 350 in one structure, and each of them elsewhere too.
    fn game() -> MadeUp
    {
        let game = MadeUp::game(Width::Bits32);
        for at in [0x100, 0x900, 0x2000]
        {
            game.put(HEAP + at, &100_i32.to_le_bytes());
        }
        for at in [0x118, 0x1500]
        {
            game.put(HEAP + at, &50.0_f32.to_le_bytes());
        }
        for at in [0xF0, 0x908, 0x3000]
        {
            game.put(HEAP + at, &350_i32.to_le_bytes());
        }
        return game;
    }

    #[test]
    fn values_that_stand_together_are_found_in_any_order()
    {
        let game = game();
        assert_eq!(found(&game, &["i32:100", "f32:50", "i32:350"], 64), [vec![0x100, 0x118, 0xF0]]);
        assert_eq!(found(&game, &["i32:350", "i32:100"], 64), [vec![0xF0, 0x100], vec![0x908, 0x900]]);
        assert!(found(&game, &["i32:100", "f32:50", "i32:350"], 0x20).is_empty(), "they need 0x2C bytes");
        assert_eq!(found(&game, &["i32:90..110", "f32:49..51", "i32:350"], 64).len(), 1);
    }

    #[test]
    fn the_same_value_twice_needs_two_places()
    {
        let game = game();
        assert!(found(&game, &["i32:100", "i32:100"], 64).is_empty());
        game.put(HEAP + 0x908 + 4, &100_i32.to_le_bytes());
        assert_eq!(found(&game, &["i32:100", "i32:100", "i32:350"], 64), [vec![0x900, 0x90C, 0x908]]);
    }

    #[test]
    fn what_tells_nothing_is_refused_in_words()
    {
        let game = MadeUp::game(Width::Bits32);
        let refusal = |texts: &[&str], within: u64| return find_group(&game, &members(texts), within, &Area::default(), &Progress::default()).expect_err("refused");
        assert!(refusal(&["i32:1"], 64).contains("2 to"));
        assert!(refusal(&["i32:1", "i32:2"], 4).contains("no size"));
        assert!(Member::parse("100").expect_err("no kind").contains("i32:100"));
        assert!(Member::parse("i33:100").expect_err("no such kind").contains("i33"));
        assert!(Member::parse("i32:up").expect_err("nothing to compare with").contains("nothing about"));
    }
}
