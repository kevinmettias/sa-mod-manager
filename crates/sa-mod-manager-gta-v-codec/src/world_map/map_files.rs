//! What stands where in the world of GTA V (`.ymap`), and what the game knows of each kind of
//! thing (`.ytyp`), from files of the game's own install that were unpacked before. Both are
//! lists of blocks, as noted in `docs/formats/gta-v-save.md`, "Map files without a key". A
//! model is named by the hash of its name in small letters.

use super::resource::system_offset;
use crate::{read_u16_le, read_u32_le};

/// Where the list of the blocks of a file lies, and how many it holds.
const BLOCK_LIST: usize = 0x30;
const BLOCK_COUNT: usize = 0x4C;
/// A row of the list: the type hash of the block, its bytes and its pointer.
const ROW_BYTES: usize = 16;
const BLOCK_LENGTH: usize = 4;
const BLOCK_POINTER: usize = 8;
/// How many blocks are looked at: a file has some hundred at most.
const MOST_BLOCKS: usize = 4096;

/// The block that says what the file is: its name and that of the file with the simple
/// versions of its things.
const MAP: u32 = 0xd359_3fa6;
const MAP_NAME: usize = 8;
const MAP_PARENT: usize = 12;
const MAP_FLAGS: usize = 16;
/// The game does not load the file by itself: one of its scripts asks for it.
const IS_ASKED_FOR: u32 = 1;

/// The block of things.
const THINGS: u32 = 0xce50_1483;
const THING_BYTES: usize = 128;
const MODEL: usize = 8;
const PLACE: usize = 32;
const TURN: usize = 48;
const SCALE: usize = 64;
const PARENT: usize = 72;
const SEEN_FROM: usize = 76;
const CHILDREN_FROM: usize = 80;
const LEVEL: usize = 84;

/// The blocks of kinds of things, with how long a record of each is: plain ones, those that
/// are there only at some hours, and rooms.
const KINDS: [(u32, usize); 3] = [(0x82d6_fc83, 144), (HOURLY, 160), (0x1050_6455, 240)];
const HOURLY: u32 = 0x76b0_c56c;
const KIND_SEEN_FROM: usize = 8;
const KIND_MODEL: usize = 88;
const KIND_HOURS: usize = 144;

/// How far a place may lie from the middle of the world and still be one.
const MOST_FROM_MIDDLE: f32 = 20_000.0;
/// No thing is that many times as large as its model.
const MOST_SCALE: f32 = 100.0;

/// How detailed a thing is. The game shows the nearest level that is near enough.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level
{
    /// The thing itself, which has a simple version.
    Itself,
    /// The thing itself, without a simple version.
    Alone,
    /// A simple version, 1 for the closest one and more for simpler ones.
    Simple(u8),
}

impl Level
{
    fn of(number: u32) -> Option<Self>
    {
        return match number
        {
            0 => Some(Self::Itself),
            5 => Some(Self::Alone),
            1..=4 => Some(Self::Simple(u8::try_from(number).ok()?)),
            // The simplest one of all came last, so it has the number after `Alone`.
            6 => Some(Self::Simple(5)),
            _ => None,
        };
    }

    /// How simple it is: 0 for a thing itself.
    #[must_use]
    pub fn simplicity(self) -> u8
    {
        return if let Self::Simple(level) = self { level } else { 0 };
    }
}

/// One thing that a map file places, in the world's metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapThing
{
    pub model: u32,
    pub place: [f32; 3],
    pub turn: [f32; 4],
    /// Along the ground and upwards.
    pub scale: [f32; 2],
    pub level: Level,
    /// The number of its simple version among the things of its own file when that one is
    /// simpler than it, and else among those of the parent file.
    pub parent: Option<u32>,
    /// From how far away the game shows it. `None` when its kind says that.
    pub seen_from: Option<f32>,
    /// Of a simple version: from how near the game shows what it stands for.
    pub gives_way: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapFile
{
    pub name: u32,
    /// 0 for none.
    pub parent: u32,
    /// Its things are there only while a script of the game wants them, as for a mission.
    pub is_asked_for: bool,
    pub things: Vec<MapThing>,
}

/// What the game knows of all things of one model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThingKind
{
    pub model: u32,
    pub seen_from: f32,
    /// The hours at which it is there, the lowest bit for midnight. `None` for all.
    pub hours: Option<u32>,
}

/// The blocks of a file that was unpacked, with their types.
fn blocks(bytes: &[u8]) -> impl Iterator<Item = (u32, &[u8])>
{
    let list = system_offset(bytes, BLOCK_LIST);
    let count = usize::from(read_u16_le(bytes, BLOCK_COUNT).unwrap_or(0)).min(MOST_BLOCKS);
    let rows = (0..count).filter_map(move |number| return bytes.get(list?.checked_add(number.checked_mul(ROW_BYTES)?)?..));
    return rows.filter_map(move |row| {
        let length = usize::try_from(read_u32_le(row, BLOCK_LENGTH)?).ok()?;
        let start = system_offset(row, BLOCK_POINTER)?;
        return Some((read_u32_le(row, 0)?, bytes.get(start..start.checked_add(length)?)?));
    });
}

/// A map file, unpacked. `None` for a list of kinds or anything else. A thing that does not
/// read as one stays in the list, nowhere: others are named by their number in it.
#[must_use]
pub fn read_map_file(bytes: &[u8]) -> Option<MapFile>
{
    let (_, about) = blocks(bytes).find(|(kind, _)| return *kind == MAP)?;
    let records = blocks(bytes).filter(|(kind, _)| return *kind == THINGS).flat_map(|(_, block)| return block.chunks_exact(THING_BYTES));
    return Some(MapFile {
        name: read_u32_le(about, MAP_NAME)?,
        parent: read_u32_le(about, MAP_PARENT)?,
        is_asked_for: read_u32_le(about, MAP_FLAGS)? & IS_ASKED_FOR != 0,
        things: records.map(thing).collect(),
    });
}

fn thing(record: &[u8]) -> MapThing
{
    let nothing = MapThing { model: 0, place: [0.0; 3], turn: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 2], level: Level::Alone, parent: None, seen_from: None, gives_way: 0.0 };
    let read = || {
        let level = Level::of(read_u32_le(record, LEVEL)?)?;
        let place = floats::<3>(record, PLACE)?;
        let ([seen_from], [gives_way]) = (floats(record, SEEN_FROM)?, floats::<1>(record, CHILDREN_FROM)?);
        let scale = floats::<2>(record, SCALE).filter(|scale| return scale.iter().all(|times| return *times > 0.0 && *times < MOST_SCALE));
        return place.iter().all(|part| return part.abs() < MOST_FROM_MIDDLE).then_some(MapThing {
            model: read_u32_le(record, MODEL)?,
            place,
            turn: turn(floats(record, TURN)?),
            scale: scale.unwrap_or([1.0; 2]),
            level,
            // -1 for none.
            parent: read_u32_le(record, PARENT).filter(|parent| return i32::try_from(*parent).is_ok()),
            seen_from: Some(seen_from).filter(|distance| return *distance >= 0.0),
            gives_way: gives_way.max(0.0),
        });
    };
    return read().unwrap_or(nothing);
}

/// The file has the world as the thing sees it, so it is turned the other way.
fn turn([x, y, z, real]: [f32; 4]) -> [f32; 4]
{
    let length = (x * x + y * y + z * z + real * real).sqrt();
    if length < f32::EPSILON
    {
        return [0.0, 0.0, 0.0, 1.0];
    }
    return [-x / length, -y / length, -z / length, real / length];
}

/// So many numbers with a point; `None` as well when one of them is no number.
fn floats<const N: usize>(record: &[u8], at: usize) -> Option<[f32; N]>
{
    let bytes = record.get(at..)?.as_chunks::<4>().0.first_chunk::<N>()?;
    return Some(bytes.map(f32::from_le_bytes)).filter(|floats| return floats.iter().all(|float| return float.is_finite()));
}

/// The kinds of things in a file that was unpacked. A map file has none.
#[must_use]
pub fn read_thing_kinds(bytes: &[u8]) -> Vec<ThingKind>
{
    let of_block = |(kind, block): (u32, &[u8])| {
        let length = KINDS.iter().find(|(own, _)| return *own == kind).map(|(_, length)| return *length)?;
        let read = |record: &[u8]| {
            let hours = if kind == HOURLY { Some(read_u32_le(record, KIND_HOURS)?) } else { None };
            return Some(ThingKind { model: read_u32_le(record, KIND_MODEL)?, seen_from: floats::<1>(record, KIND_SEEN_FROM)?[0], hours });
        };
        return Some(block.chunks_exact(length).filter_map(read).collect::<Vec<_>>());
    };
    return blocks(bytes).filter_map(of_block).flatten().collect();
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
pub(super) mod tests
{
    use super::*;

    /// A file with a list of these blocks.
    pub(in super::super) fn file_of(blocks: &[(u32, Vec<u8>)]) -> Vec<u8>
    {
        let list = 0x100usize;
        let mut bytes = vec![0u8; list + ROW_BYTES * blocks.len()];
        let mut put = |at: usize, value: u32| bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(0, 0x4069_b018);
        put(4, 1);
        put(BLOCK_LIST, 0x5000_0000 | list as u32);
        put(BLOCK_COUNT, blocks.len() as u32);
        let mut at = list + ROW_BYTES * blocks.len();
        for (number, (kind, block)) in blocks.iter().enumerate()
        {
            let row = list + ROW_BYTES * number;
            put(row, *kind);
            put(row + BLOCK_LENGTH, block.len() as u32);
            put(row + BLOCK_POINTER, 0x5000_0000 | at as u32);
            at += block.len();
        }
        bytes.extend(blocks.iter().flat_map(|(_, block)| return block.iter().copied()));
        return bytes;
    }

    /// A record of so many bytes with these numbers at their places.
    fn record(length: usize, numbers: &[(usize, u32)]) -> Vec<u8>
    {
        let mut record = vec![0u8; length];
        for (at, number) in numbers
        {
            record[*at..*at + 4].copy_from_slice(&number.to_le_bytes());
        }
        return record;
    }

    fn about(name: u32, parent: u32) -> (u32, Vec<u8>)
    {
        return (MAP, record(64, &[(MAP_NAME, name), (MAP_PARENT, parent)]));
    }

    /// A thing of a model on a level at a place along the first axis.
    fn placed(model: u32, level: u32, x: f32, more: &[(usize, u32)]) -> Vec<u8>
    {
        let one = 1.0_f32.to_bits();
        let mut numbers = vec![(MODEL, model), (PLACE, x.to_bits()), (TURN + 12, one), (SCALE, one), (SCALE + 4, one), (PARENT, u32::MAX), (LEVEL, level)];
        numbers.extend_from_slice(more);
        return record(THING_BYTES, &numbers);
    }

    /// A map file of things, each a model on a level at a place, with its parent.
    pub(in super::super) fn map_of(name: u32, parent: u32, things: &[(u32, u32, f32, Option<u32>)]) -> Vec<u8>
    {
        let things = things.iter().flat_map(|(model, level, x, parent)| return placed(*model, *level, *x, &[(PARENT, parent.unwrap_or(u32::MAX))])).collect();
        return file_of(&[about(name, parent), (THINGS, things)]);
    }

    #[test]
    fn a_map_file_says_what_stands_where_how_large_and_what_stands_for_it()
    {
        let far = |number: f32| return number.to_bits();
        let house = placed(7, 0, 90.0, &[(SCALE, far(0.5)), (SCALE + 4, far(2.0)), (PARENT, 3), (SEEN_FROM, far(120.0)), (TURN + 8, far(1.0))]);
        let simple = placed(8, 1, 95.0, &[(CHILDREN_FROM, far(150.0)), (SEEN_FROM, far(-1.0))]);
        let file = file_of(&[about(1, 2), (0xf48f_9112, vec![0; 64]), (THINGS, [house, simple].concat()), (THINGS, placed(9, 5, 1.0, &[]))]);
        let map = read_map_file(&file).expect("a map file");
        assert_eq!((map.name, map.parent, map.things.len()), (1, 2, 3), "the blocks of things follow each other");
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert_eq!(map.things[0], MapThing { model: 7, place: [90.0, 0.0, 0.0], turn: [0.0, 0.0, -half, half], scale: [0.5, 2.0], level: Level::Itself, parent: Some(3), seen_from: Some(120.0), gives_way: 0.0 });
        assert_eq!((map.things[1].level, map.things[1].gives_way, map.things[1].seen_from, map.things[1].parent), (Level::Simple(1), 150.0, None, None));
        assert_eq!(map.things[2].level, Level::Alone);
    }

    #[test]
    fn a_map_file_says_whether_a_script_has_to_ask_for_it()
    {
        let of_flags = |flags: u32| return read_map_file(&file_of(&[(MAP, record(64, &[(MAP_NAME, 1), (MAP_FLAGS, flags)]))])).map(|map| return map.is_asked_for);
        assert_eq!([0, 1, 2, 3].map(of_flags), [Some(false), Some(true), Some(false), Some(true)]);
    }

    #[test]
    fn a_thing_that_cannot_be_read_keeps_its_number()
    {
        let torn = placed(7, 0, f32::NAN, &[]);
        let map = read_map_file(&file_of(&[about(1, 0), (THINGS, [torn, placed(8, 6, 1.0, &[])].concat())])).expect("a map file");
        assert_eq!(map.things.iter().map(|thing| return thing.model).collect::<Vec<_>>(), [0, 8]);
        assert_eq!(map.things[1].level.simplicity(), 5, "the simplest of all");
    }

    #[test]
    fn a_kind_says_from_where_it_is_seen_and_when_it_is_there()
    {
        let plain = record(144, &[(KIND_MODEL, 7), (KIND_SEEN_FROM, 55.0_f32.to_bits())]);
        let lamp = record(160, &[(KIND_MODEL, 8), (KIND_SEEN_FROM, 300.0_f32.to_bits()), (KIND_HOURS, 0x01e0_007f)]);
        let file = file_of(&[(KINDS[0].0, plain), (HOURLY, lamp)]);
        assert_eq!(read_thing_kinds(&file), [ThingKind { model: 7, seen_from: 55.0, hours: None }, ThingKind { model: 8, seen_from: 300.0, hours: Some(0x01e0_007f) }]);
        assert!(read_map_file(&file).is_none() && read_thing_kinds(&map_of(1, 0, &[(7, 0, 1.0, None)])).is_empty());
    }

    #[test]
    fn anything_that_is_no_map_file_has_nothing_in_it()
    {
        assert!(read_map_file(&[]).is_none() && read_map_file(&[0; 0x100]).is_none());
        let mut file = map_of(1, 0, &[(7, 0, 1.0, None)]);
        file[BLOCK_LIST + 1] = 0xff;
        assert!(read_map_file(&file).is_none(), "its list lies beyond its end");
    }
}
