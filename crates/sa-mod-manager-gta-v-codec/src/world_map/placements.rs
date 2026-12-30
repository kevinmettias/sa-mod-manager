//! What stands where in the world of GTA V, from the map files (`.ymap`) of the game's own
//! install, found without the archive's index. The blocks that are read here are the ones
//! noted in `docs/formats/gta-v-save.md`, "Map files without a key": things, rooms and
//! parking places. Their model is the hash of the model's name in small letters (the
//! one-at-a-time hash), which the drawable dictionaries name in full.

use std::ops::ControlFlow;

use miniz_oxide::inflate::decompress_to_vec_with_limit;

use super::Archive;
use super::resource::{RESOURCE_HEADER, inflate_prefix, system_offset};
use crate::{CodecError, read_u16_le, read_u32_le};

/// A map file of GTA V, unpacked, holds this at offset 0x10.
pub(super) const MAP_FILE: u32 = 0x5052_4430;
/// Where the list of the blocks of a map file lies, and how many it holds.
const BLOCK_LIST: usize = 0x30;
const BLOCK_COUNT: usize = 0x4C;
/// A row of the list: the type hash of the block, its bytes and its pointer.
const ROW_BYTES: usize = 16;
const BLOCK_TYPE: usize = 0;
const BLOCK_LENGTH: usize = 4;
const BLOCK_POINTER: usize = 8;
/// The blocks of things, rooms and parking places.
const THINGS: u32 = 0xce50_1483;
const ROOMS: u32 = 0x09cc_28be;
const PARKING: u32 = 0x6ee8_3bdf;
/// A thing and a room: the hash of the model's name at 8, the place at 32.
const THING_BYTES: usize = 128;
const ROOM_BYTES: usize = 160;
const MODEL: usize = 8;
const PLACE: usize = 32;
/// A parking place: 80 bytes, the place at 16 and the hash of the model's name at 44, 0 for
/// any car.
const PARKING_BYTES: usize = 80;
const PARKING_PLACE: usize = 16;
const PARKING_MODEL: usize = 44;
/// How far a place may lie from the middle of the world and still be one.
const MOST_FROM_MIDDLE: f32 = 20_000.0;
/// Enough packed bytes to hold a whole map file, and the most it may inflate to.
const MOST_PACKED: usize = 4 * 1024 * 1024;
const MOST_INFLATED: usize = 32 * 1024 * 1024;
/// How many blocks are visited before the file is let go: a map file has a handful.
const MOST_BLOCKS: usize = 64;

/// One thing of the world that the game's map files place: what its model is, by the hash
/// of the model's name, and where it stands in the world's metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement
{
    pub model: u32,
    pub place: [f32; 3],
    /// A parking place is one that only a car may stand at, its model 0 for any model.
    pub is_parking: bool,
}

/// Read every thing and parking place that the map files of an archive place. `read` returns
/// the asked bytes of the archive, which is `archive_size` bytes long, as for the map's other
/// readers: the archive is scanned block by block, and its index is never needed.
///
/// # Errors
///
/// When the archive cannot be read.
pub fn read_placements(archive_size: u64, read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>) -> Result<Vec<Placement>, CodecError>
{
    let mut archive = Archive { name: "the archive", size: archive_size, read };
    let mut found: Vec<Placement> = Vec::new();
    archive.visit_resources(&mut |archive, block_at| {
        let stream_at = block_at.saturating_add(RESOURCE_HEADER as u64);
        let head = archive.read_up_to(stream_at, 256)?;
        // Only a map file has the magic: inflate just enough to look at it.
        if inflate_prefix(&head, 0x14).get(0x10..0x14).and_then(read_u32_le_slice) != Some(MAP_FILE)
        {
            return Ok(ControlFlow::Continue(()));
        }
        let packed = archive.read_up_to(stream_at, MOST_PACKED)?;
        let Ok(bytes) = decompress_to_vec_with_limit(&packed, MOST_INFLATED) else
        {
            return Ok(ControlFlow::Continue(()));
        };
        found.extend(placements_in(&bytes));
        return Ok(ControlFlow::Continue(()));
    })?;
    return Ok(found);
}

fn read_u32_le_slice(bytes: &[u8]) -> Option<u32>
{
    return Some(u32::from_le_bytes(bytes.first_chunk::<4>()?.to_owned()));
}

/// The things, rooms and parking places in one map file, unpacked. Anything that does not
/// read as one is left out.
pub(super) fn placements_in(bytes: &[u8]) -> Vec<Placement>
{
    let mut found = Vec::new();
    let Some(list) = system_offset(bytes, BLOCK_LIST) else
    {
        return found;
    };
    let count = usize::from(read_u16_le(bytes, BLOCK_COUNT).unwrap_or(0)).min(MOST_BLOCKS);
    for row in (0..count).filter_map(|number| return bytes.get(list.checked_add(number.checked_mul(ROW_BYTES)?)?..))
    {
        let kind = read_u32_le(row, BLOCK_TYPE).unwrap_or(0);
        let length = usize::try_from(read_u32_le(row, BLOCK_LENGTH).unwrap_or(0)).unwrap_or(usize::MAX);
        let Some(block) = system_offset(row, BLOCK_POINTER).and_then(|at| return bytes.get(at..at.checked_add(length)?)) else
        {
            continue;
        };
        match kind
        {
            THINGS | ROOMS =>
            {
                let stride = if kind == THINGS { THING_BYTES } else { ROOM_BYTES };
                for record in block.chunks_exact(stride)
                {
                    if let Some(model) = read_u32_le(record, MODEL).filter(|model| return *model != 0)
                        && let Some(place) = place_at(record, PLACE)
                    {
                        found.push(Placement { model, place, is_parking: false });
                    }
                }
            }
            PARKING =>
            {
                for spot in block.chunks_exact(PARKING_BYTES)
                {
                    if let Some(place) = place_at(spot, PARKING_PLACE)
                    {
                        found.push(Placement { model: read_u32_le(spot, PARKING_MODEL).unwrap_or(0), place, is_parking: true });
                    }
                }
            }
            _ => {}
        }
    }
    return found;
}

/// x, y and height at `at`: three numbers of the world that make sense.
fn place_at(bytes: &[u8], at: usize) -> Option<[f32; 3]>
{
    let number = |more: usize| -> Option<f32> {
        let four = bytes.get(at.checked_add(more)?..)?.first_chunk::<4>()?;
        return Some(f32::from_le_bytes(*four));
    };
    let place = [number(0)?, number(4)?, number(8)?];
    let is_plane = place.iter().all(|part| return part.is_finite() && part.abs() < MOST_FROM_MIDDLE);
    return is_plane.then_some(place);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// A map file with a block list of rows, each of its blocks.
    fn map_file(blocks: &[(u32, Vec<u8>)]) -> Vec<u8>
    {
        let list = 0x100usize;
        let mut bytes = vec![0u8; 0x100];
        bytes[0x10..0x14].copy_from_slice(&MAP_FILE.to_le_bytes());
        bytes[BLOCK_LIST..BLOCK_LIST + 4].copy_from_slice(&(0x5000_0000_u32 | list as u32).to_le_bytes());
        bytes[BLOCK_COUNT..BLOCK_COUNT + 2].copy_from_slice(&u16::try_from(blocks.len()).unwrap_or(0).to_le_bytes());
        bytes.resize(list + ROW_BYTES * blocks.len(), 0);
        let mut at = list + ROW_BYTES * blocks.len();
        for (number, (kind, block)) in blocks.iter().enumerate()
        {
            let row = list + ROW_BYTES * number;
            bytes[row + BLOCK_TYPE..row + BLOCK_TYPE + 4].copy_from_slice(&kind.to_le_bytes());
            bytes[row + BLOCK_LENGTH..row + BLOCK_LENGTH + 4].copy_from_slice(&u32::try_from(block.len()).unwrap_or(0).to_le_bytes());
            bytes[row + BLOCK_POINTER..row + BLOCK_POINTER + 4].copy_from_slice(&(0x5000_0000_u32 | at as u32).to_le_bytes());
            bytes.extend_from_slice(block);
            at += block.len();
        }
        return bytes;
    }

    /// A record of so many bytes: its model at `model_at`, its place at `place_at`.
    fn record(bytes: usize, (model_at, place_at): (usize, usize), model: u32, place: [f32; 3]) -> Vec<u8>
    {
        let mut record = vec![0u8; bytes];
        for (number, part) in place.iter().enumerate()
        {
            record[place_at + number * 4..place_at + number * 4 + 4].copy_from_slice(&part.to_le_bytes());
        }
        record[model_at..model_at + 4].copy_from_slice(&model.to_le_bytes());
        return record;
    }

    #[test]
    fn things_rooms_and_parking_places_are_read_and_other_blocks_are_left_out()
    {
        let mut things = record(THING_BYTES, (MODEL, PLACE), 0x07dc_bb9c, [966.086, -114.839, 75.241]);
        things.extend(record(THING_BYTES, (MODEL, PLACE), 0, [1.0, 2.0, 3.0]));
        let rooms = record(ROOM_BYTES, (MODEL, PLACE), 0x2c90_c790, [1859.854, 4359.184, 10.441]);
        let spots = record(PARKING_BYTES, (PARKING_MODEL, PARKING_PLACE), 0x1234_5678, [1380.936, 3669.761, 32.591]);
        let file = map_file(&[(0xf48f_9112, vec![0; 64]), (THINGS, things), (ROOMS, rooms), (PARKING, spots)]);
        let found = placements_in(&file);
        assert_eq!(found.len(), 3, "a thing without a model is left out");
        assert_eq!(found[0], Placement { model: 0x07dc_bb9c, place: [966.086, -114.839, 75.241], is_parking: false });
        assert_eq!(found[1], Placement { model: 0x2c90_c790, place: [1859.854, 4359.184, 10.441], is_parking: false });
        assert_eq!(found[2], Placement { model: 0x1234_5678, place: [1380.936, 3669.761, 32.591], is_parking: true });
    }

    #[test]
    fn anything_that_is_no_map_file_has_nothing_in_it()
    {
        assert!(placements_in(&[]).is_empty());
        assert!(placements_in(&[0; 0x100]).is_empty());
        // A file whose block list points beyond its end gives what it can, and nothing else.
        let mut file = map_file(&[(THINGS, record(THING_BYTES, (MODEL, PLACE), 7, [1.0, 2.0, 3.0]))]);
        file[BLOCK_LIST] = 0xff;
        assert!(placements_in(&file).is_empty());
    }
}
