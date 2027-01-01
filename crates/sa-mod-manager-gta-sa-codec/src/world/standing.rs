//! What stands where: the text lists (`.ipl`) and those of the archive.
//!
//! Something large has a second, simple version that is shown from afar. It stands in the
//! text list, and whatever it stands for names it by its place in that list.

use std::collections::HashSet;

use sa_mod_manager_world_scene::Placed;

use crate::{read_i32, read_u32};

const PLACED: &str = "inst";
const END: &str = "end";
/// A line of the text list: number, name, interior, place, turn and the far version.
const TEXT_PARTS: usize = 11;

const BINARY: &[u8] = b"bnry";
const BINARY_COUNT: usize = 4;
const BINARY_START: usize = 0x1C;
const BINARY_BYTES: usize = 40;

/// What stands outside, and what stands both outside and in every building.
const OUTSIDE: [i32; 2] = [0, 13];
/// The interior is in the lowest byte; the others say more about the thing.
const INTERIOR: i32 = 0xFF;

/// What stands outside.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Standing
{
    /// The things themselves.
    pub(super) near: Vec<Thing>,
    /// Their versions for far away.
    pub(super) far: Vec<Thing>,
}

impl Standing
{
    pub(super) fn add(&mut self, other: Self)
    {
        self.near.extend(other.near);
        self.far.extend(other.far);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Thing
{
    pub(super) model: u32,
    place: [f32; 3],
    turn: [f32; 4],
    interior: i32,
    /// Where its version for far away stands in the text list, if it has one.
    far: Option<usize>,
}

impl Thing
{
    pub(super) fn placed(&self, model: u32) -> Placed
    {
        // The game keeps how the world is turned around the thing, which is the other way around.
        let [x, y, z, real] = self.turn;
        return Placed { model, place: self.place, turn: [-x, -y, -z, real], ..Placed::default() };
    }

    fn is_outside(&self) -> bool
    {
        return OUTSIDE.contains(&(self.interior & INTERIOR));
    }
}

/// The things of a text list. Those that cannot be read stay as gaps, because others name
/// them by their place.
pub(super) fn text_things(bytes: &[u8]) -> Vec<Option<Thing>>
{
    let text = String::from_utf8_lossy(bytes);
    let lines = text.lines().map(str::trim).filter(|line| return !line.is_empty() && !line.starts_with('#'));
    return lines.skip_while(|line| return !line.eq_ignore_ascii_case(PLACED)).skip(1).take_while(|line| return !line.eq_ignore_ascii_case(END)).map(text_thing).collect();
}

fn text_thing(line: &str) -> Option<Thing>
{
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    if parts.len() != TEXT_PARTS
    {
        return None;
    }
    let number = |place: usize| return parts.get(place)?.parse::<f32>().ok().filter(|number| return number.is_finite());
    let whole = |place: usize| return parts.get(place)?.parse::<i32>().ok();
    return Some(Thing {
        model: parts.first()?.parse().ok()?,
        interior: whole(2)?,
        place: [number(3)?, number(4)?, number(5)?],
        turn: [number(6)?, number(7)?, number(8)?, number(9)?],
        far: usize::try_from(whole(10)?).ok(),
    });
}

/// The things of one of the archive's lists; none when it is not one.
pub(super) fn binary_things(bytes: &[u8]) -> Vec<Thing>
{
    let place = |offset: usize| return usize::try_from(read_u32(bytes, offset)?).ok();
    let (Some(true), Some(count), Some(start)) = (bytes.get(..4).map(|tag| return tag == BINARY), place(BINARY_COUNT), place(BINARY_START)) else
    {
        return Vec::new();
    };
    return bytes.get(start..).unwrap_or(&[]).chunks_exact(BINARY_BYTES).take(count).filter_map(binary_thing).collect();
}

fn binary_thing(bytes: &[u8]) -> Option<Thing>
{
    let number = |place: usize| return read_u32(bytes, place).map(f32::from_bits).filter(|number| return number.is_finite());
    return Some(Thing {
        place: [number(0)?, number(4)?, number(8)?],
        turn: [number(12)?, number(16)?, number(20)?, number(24)?],
        model: read_u32(bytes, 28)?,
        interior: read_i32(bytes, 32)?,
        far: usize::try_from(read_i32(bytes, 36)?).ok(),
    });
}

/// What stands outside of a text list and of the archive's lists that belong to it.
pub(super) fn outside(texts: Vec<Option<Thing>>, streamed: Vec<Thing>) -> Standing
{
    let named: HashSet<usize> = texts.iter().flatten().chain(&streamed).filter_map(|thing| return thing.far).collect();
    let mut standing = Standing::default();
    for (place, thing) in texts.into_iter().enumerate()
    {
        let list = if named.contains(&place) { &mut standing.far } else { &mut standing.near };
        list.extend(thing);
    }
    standing.near.extend(streamed);
    standing.near.retain(Thing::is_outside);
    standing.far.retain(Thing::is_outside);
    return standing;
}

#[cfg(test)]
mod tests
{
    use super::*;

    const LIST: &[u8] = b"# made up\r\ninst\r\n\
        10, lodtower, 0, 1.0, 2.0, 3.0, 0, 0, 0, 1, -1\r\n\
        11, tower, 0, 1.0, 2.0, 3.0, 0, 0, 0.6, 0.8, 0\r\n\
        12, chair, 5, 9.0, 9.0, 9.0, 0, 0, 0, 1, -1\r\n\
        13, lodbridge, 0, 4.0, 4.0, 4.0, 0, 0, 0, 1, -1\r\n\
        14, hill, 256, 5.0, 5.0, 5.0, 0, 0, 0, 1, -1\r\nend\r\ncull\r\n1, 2\r\nend\r\n";

    fn streamed(model: u32, far: i32) -> Vec<u8>
    {
        let mut bytes = vec![0; 0x4C];
        bytes.splice(..4, BINARY.iter().copied());
        bytes.splice(4..8, 1_u32.to_le_bytes());
        bytes.splice(0x1C..0x20, 0x4C_u32.to_le_bytes());
        for number in [7.0_f32, 8.0, 9.0, 0.0, 0.0, 0.0, 1.0]
        {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend(model.to_le_bytes());
        bytes.extend(0_i32.to_le_bytes());
        bytes.extend(far.to_le_bytes());
        return bytes;
    }

    #[test]
    fn the_things_themselves_are_told_from_their_versions_for_far_away()
    {
        let standing = outside(text_things(LIST), binary_things(&streamed(20, 3)));
        let models = |things: &[Thing]| return things.iter().map(|thing| return thing.model).collect::<Vec<_>>();
        assert_eq!(models(&standing.near), [11, 14, 20], "the tower, the hill and the bridge out of the archive");
        assert_eq!(models(&standing.far), [10, 13]);
        assert_eq!(standing.near.last().map(|thing| return thing.place), Some([7.0, 8.0, 9.0]));
    }

    #[test]
    fn a_thing_is_turned_the_other_way_around_than_it_is_written()
    {
        let things = text_things(LIST);
        let tower = things.get(1).cloned().flatten().expect("the tower").placed(0);
        let [x, y, _] = tower.turned([1.0, 0.0, 0.0]);
        assert!(x > 0.0 && y < 0.0, "{x}, {y}");
    }

    #[test]
    fn what_is_no_list_has_nothing_in_it()
    {
        assert!(binary_things(b"none").is_empty());
        assert!(binary_things(&[]).is_empty());
        assert!(text_things(b"cull\nend\n").is_empty());
    }
}
