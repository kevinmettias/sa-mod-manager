//! Lists of equal records in the memory of a program: its people, its vehicles, its shops.
//!
//! The program goes on while it is read. So a list is copied at once, and what is said of it comes from the copy.

use crate::space::Space;
use sa_mod_manager_byte_editing::records::{REACH, Records, likely_lengths};
use sa_mod_manager_byte_editing::source::Copied;

/// A list is copied up to this size, again and again while it is looked at.
const MOST_COPIED: u64 = 4 * 1024 * 1024;

/// A list that was found around a place.
#[derive(Clone, Debug)]
pub struct Listed
{
    pub list: Records,
    /// The memory that it was found in.
    pub copy: Copied,
    /// The other lengths that a record can have, the most likely first.
    pub lengths: Vec<usize>,
}

/// How a list is looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked
{
    /// The place is somewhere in it. Its records have this length, or the most likely one.
    Around(Option<usize>),
    /// It begins right there, and has `count` records or as many as are alike.
    Here { length: usize, count: Option<u64> },
}

/// The stretch around a place that can be read without a gap.
fn stretch_at(space: &dyn Space, at: u64) -> Option<(u64, u64)>
{
    let mut stretch: Option<(u64, u64)> = None;
    for region in space.regions()
    {
        stretch = match stretch
        {
            // What follows without a gap is read together with it, whatever it may be used for.
            Some((from, to)) if to == region.at => Some((from, region.end())),
            Some((_, to)) if to > at => break,
            _ => Some((region.at, region.end())),
        };
    }
    return stretch.filter(|(from, to)| return (*from..*to).contains(&at));
}

/// What stands from a place on, as far as the memory goes and no more than a list may have.
#[must_use]
pub fn copy_from(space: &dyn Space, at: u64, length: u64) -> Option<Copied>
{
    let (_, end) = stretch_at(space, at)?;
    let length = length.min(MOST_COPIED).min(end.saturating_sub(at));
    let mut bytes = vec![0; usize::try_from(length).ok()?];
    return space.read(at, &mut bytes).then_some(Copied { at, bytes });
}

/// The list at a place.
///
/// # Errors
/// When nothing can be read there, or it is in no list.
pub fn list_at(space: &dyn Space, at: u64, asked: Asked) -> Result<Listed, String>
{
    let nothing = || return format!("the program has nothing at {at:X}");
    let reach = u64::try_from(REACH).unwrap_or(u64::MAX);
    let length = match asked
    {
        Asked::Around(length) => length,
        Asked::Here { length: 0, .. } => return Err("a record has at least one byte".to_string()),
        Asked::Here { length, count } =>
        {
            let wanted = count.map_or(reach.saturating_mul(2), |count| return count.saturating_mul(u64::try_from(length).unwrap_or(u64::MAX)));
            let copy = copy_from(space, at, wanted).ok_or_else(nothing)?;
            let list = Records::given(&copy, at, length, count);
            return Ok(Listed { list, copy, lengths: Vec::new() });
        }
    };
    let (from, _) = stretch_at(space, at).ok_or_else(nothing)?;
    let from = from.max(at.saturating_sub(reach));
    let copy = copy_from(space, from, at.saturating_sub(from).saturating_add(reach)).ok_or_else(nothing)?;
    let list = Records::around(&copy, at, length).ok_or_else(|| return format!("no list of equal records is around {at:X}"))?;
    let lengths = likely_lengths(&copy, at);
    return Ok(Listed { list, copy, lengths });
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::made_up::MadeUp;
    use crate::space::Width;

    const HEAP: u64 = 0x100_0000;

    /// Twenty people of 24 bytes: a number, what they have left, a place, and who they are with.
    fn game() -> MadeUp
    {
        let game = MadeUp::game(Width::Bits32);
        for index in 0..20_u8
        {
            let mut person = u32::from(index + 1).to_le_bytes().to_vec();
            for real in [100.0 - f32::from(index), 2400.5 + f32::from(index) * 3.0, -1700.25]
            {
                person.extend(real.to_le_bytes());
            }
            person.extend([index % 4 + 1, 0, 0, 0, 0, 0, 0, 0]);
            game.put(HEAP + 0x200 + u64::from(index) * 24, &person);
        }
        return game;
    }

    #[test]
    fn a_list_is_found_near_the_beginning_of_a_stretch()
    {
        let found = list_at(&game(), HEAP + 0x200 + 7 * 24 + 5, Asked::Around(None)).expect("a list");
        assert_eq!((found.list.length, found.list.count >= 19, found.copy.at), (24, true, HEAP), "{:?}", found.list);
        let health = found.list.columns.iter().find(|column| return found.list.place(0, column) % 24 == (HEAP + 0x204) % 24).expect("a column");
        let row = (HEAP + 0x204 + 7 * 24 - found.list.from) / 24;
        assert_eq!(found.list.cell(&found.copy, row, health), "93");
    }

    #[test]
    fn a_list_that_is_known_begins_where_it_is_said_to()
    {
        let found = list_at(&game(), HEAP + 0x200, Asked::Here { length: 24, count: Some(20) }).expect("a list");
        assert_eq!((found.list.from, found.list.count, found.copy.at, found.copy.bytes.len()), (HEAP + 0x200, 20, HEAP + 0x200, 480));
        // It cannot go on where the memory ends.
        let cut = list_at(&game(), HEAP + 0x3FF0, Asked::Here { length: 8, count: Some(100) }).expect("a list");
        assert_eq!(cut.list.count, 2);
    }

    #[test]
    fn where_nothing_is_there_is_no_list()
    {
        assert!(list_at(&game(), 0x200_0000, Asked::Around(None)).expect_err("refused").contains("nothing at 2000000"));
        assert!(list_at(&game(), 0x200_0000, Asked::Here { length: 8, count: Some(2) }).is_err());
        assert!(list_at(&game(), HEAP + 0x2000, Asked::Around(None)).expect_err("refused").contains("no list"));
    }

    #[test]
    fn stretches_side_by_side_are_one()
    {
        let mut game = game();
        game.load("", HEAP + 0x4000, 0x1000, false);
        assert_eq!(stretch_at(&game, HEAP + 0x10), Some((HEAP, HEAP + 0x5000)));
        assert_eq!(stretch_at(&game, 0x40_0010), Some((0x40_0000, 0x40_1000)));
    }
}
