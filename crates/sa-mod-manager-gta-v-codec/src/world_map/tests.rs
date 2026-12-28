//! The map reader on synthetic archives: the real resource framing with small,
//! made-up tiles between blocks of noise.

use super::resource::{BLOCK_BYTES, RESOURCE_HEADER, SYSTEM_PAGE, starts_deflate_stream};
use super::*;

const BASE_SIDE: usize = 8;
const DETAIL_SIDE: usize = 16;
const LIST_AT: usize = 0x100;
const RECORD_AT: usize = 0x140;
const NAME_AT: usize = 0x200;
const PAGES_AT: usize = 0x300;
const NOISE_AT: usize = 0x400;

/// Which game a tile is stored for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout
{
    Enhanced,
    Legacy,
}

/// One made-up tile: every pixel block is the same.
struct Tile
{
    layout: Layout,
    name: String,
    side: usize,
    format: u8,
    block: Vec<u8>,
}

/// A BC1 block of one colour, given as a 5-6-5 value.
fn solid(colour: u16) -> Vec<u8>
{
    let mut block = colour.to_le_bytes().to_vec();
    block.resize(8, 0);
    return block;
}

/// A BC3 block of one colour and one opacity.
pub(super) fn solid_with_alpha(colour: u16, alpha: u8) -> Vec<u8>
{
    let mut block = vec![alpha, 0, 0, 0, 0, 0, 0, 0];
    block.extend_from_slice(&solid(colour));
    return block;
}

fn base_tile(index: usize, colour: u16) -> Tile
{
    return Tile {
        layout: Layout::Enhanced,
        name: format!("minimap_{}_{}", index / 2, index % 2),
        side: BASE_SIDE,
        format: 0x47,
        block: solid(colour),
    };
}

fn detail_tile(index: usize, colour: u16, alpha: u8) -> Tile
{
    return Tile {
        layout: Layout::Enhanced,
        name: format!("minimap_sea_{}_{}", index / 2, index % 2),
        side: DETAIL_SIDE,
        format: 0x4d,
        block: solid_with_alpha(colour, alpha),
    };
}

pub(super) fn put(bytes: &mut [u8], at: usize, value: &[u8])
{
    bytes[at..at + value.len()].copy_from_slice(value);
}

pub(super) fn noise(length: usize, seed: u32) -> Vec<u8>
{
    let mut state = seed;
    return (0..length)
        .map(|_| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            return state.to_be_bytes()[0];
        })
        .collect();
}

impl Tile
{
    fn resource(&self) -> Vec<u8>
    {
        let blocks = (self.side / 4) * (self.side / 4);
        let mut bytes = vec![0u8; SYSTEM_PAGE];
        let system = |at: usize| {
            return (0x5000_0000 + u64::try_from(at).expect("offset")).to_le_bytes();
        };
        put(&mut bytes, 0x08, &system(PAGES_AT));
        put(&mut bytes, 0x30, &system(LIST_AT));
        put(&mut bytes, 0x38, &1u16.to_le_bytes());
        put(&mut bytes, LIST_AT, &system(RECORD_AT));
        let side = u16::try_from(self.side).expect("side").to_le_bytes();
        put(&mut bytes, RECORD_AT + 0x28, &system(NAME_AT));
        match self.layout
        {
            Layout::Enhanced =>
            {
                put(&mut bytes, RECORD_AT + 0x08, &u32::try_from(blocks).expect("blocks").to_le_bytes());
                let block_bytes = u32::try_from(self.block.len()).expect("block");
                put(&mut bytes, RECORD_AT + 0x0c, &block_bytes.to_le_bytes());
                put(&mut bytes, RECORD_AT + 0x18, &side);
                put(&mut bytes, RECORD_AT + 0x1a, &side);
                put(&mut bytes, RECORD_AT + 0x1f, &[self.format]);
                put(&mut bytes, RECORD_AT + 0x22, &[1]);
                put(&mut bytes, RECORD_AT + 0x38, &0x6000_0000u64.to_le_bytes());
            }
            Layout::Legacy =>
            {
                put(&mut bytes, RECORD_AT + 0x50, &side);
                put(&mut bytes, RECORD_AT + 0x52, &side);
                put(&mut bytes, RECORD_AT + 0x54, &1u16.to_le_bytes());
                let line_bytes = u16::try_from(self.side / 4 * self.block.len() / 4).expect("line");
                put(&mut bytes, RECORD_AT + 0x56, &line_bytes.to_le_bytes());
                put(&mut bytes, RECORD_AT + 0x58, if self.format == 0x47 { b"DXT1" } else { b"DXT5" });
                put(&mut bytes, RECORD_AT + 0x5d, &[1]);
                put(&mut bytes, RECORD_AT + 0x70, &0x6000_0000u64.to_le_bytes());
            }
        }
        put(&mut bytes, NAME_AT, self.name.as_bytes());
        put(&mut bytes, NOISE_AT, &filler());
        for _ in 0..blocks
        {
            bytes.extend_from_slice(&self.block);
        }
        return bytes;
    }

}

/// Unused system space; it makes the stream long enough for its own code.
pub(super) fn filler() -> Vec<u8>
{
    return noise(0x1000, 7).iter().map(|byte| return byte & 0x3f).collect();
}

fn archive(tiles: &[Tile]) -> Vec<u8>
{
    return archive_of(&tiles.iter().map(Tile::resource).collect::<Vec<_>>());
}

/// The resources in an archive, with other data between them.
pub(super) fn archive_of(resources: &[Vec<u8>]) -> Vec<u8>
{
    let mut bytes = noise(BLOCK_BYTES * 5, 1);
    for (index, resource) in resources.iter().enumerate()
    {
        let mut stored = noise(RESOURCE_HEADER, 99);
        stored.extend_from_slice(&miniz_oxide::deflate::compress_to_vec(resource, 6));
        assert!(starts_deflate_stream(&stored), "resource {index} must be a dynamic stream");
        bytes.extend_from_slice(&stored);
        bytes.resize(bytes.len().next_multiple_of(BLOCK_BYTES), 0);
        bytes.extend_from_slice(&noise(BLOCK_BYTES * 2, 3));
    }
    return bytes;
}

fn read(bytes: &[u8]) -> Result<MapImage, CodecError>
{
    let size = u64::try_from(bytes.len()).expect("size");
    return read_map_image(size, &mut |offset, length| {
        let start = usize::try_from(offset).ok()?;
        return Some(bytes.get(start..start.checked_add(length)?)?.to_vec());
    });
}

fn pixel(image: &MapImage, x: usize, y: usize) -> [u8; 4]
{
    let width = usize::try_from(image.width).expect("width");
    let at = (y * width + x) * 4;
    return image.rgba[at..at + 4].try_into().expect("pixel");
}

const RED: u16 = 0xf800;
const GREEN: u16 = 0x07e0;
const BLUE: u16 = 0x001f;

#[test]
fn base_tiles_are_placed_by_row_and_column()
{
    // Stored out of order; the names decide the places.
    let mut tiles: Vec<Tile> = (0..6).map(|index| return base_tile(index, BLUE)).collect();
    tiles[1].block = solid(RED);
    tiles[4].block = solid(GREEN);
    tiles.reverse();
    let image = read(&archive(&tiles)).expect("map");
    assert_eq!((image.width, image.height), (16, 24));
    assert_eq!(pixel(&image, 0, 0), [0, 0, 255, 255]);
    assert_eq!(pixel(&image, 8, 7), [255, 0, 0, 255], "row 0, column 1");
    assert_eq!(pixel(&image, 7, 16), [0, 255, 0, 255], "row 2, column 0");
}

#[test]
fn detail_tiles_cover_the_base_as_far_as_they_are_opaque()
{
    let mut tiles: Vec<Tile> = (0..6).map(|index| return base_tile(index, BLUE)).collect();
    tiles.extend((0..6).map(|index| {
        let alpha = match index
        {
            0 => 255,
            1 => 0,
            _ => 51,
        };
        return detail_tile(index, RED, alpha);
    }));
    let image = read(&archive(&tiles)).expect("map");
    assert_eq!((image.width, image.height), (32, 48));
    assert_eq!(pixel(&image, 15, 15), [255, 0, 0, 255], "opaque");
    assert_eq!(pixel(&image, 16, 0), [0, 0, 255, 255], "transparent");
    assert_eq!(pixel(&image, 0, 16), [51, 0, 204, 255], "a fifth over the base");
    assert_eq!(image.rgba.len(), 32 * 48 * 4);
}

#[test]
fn the_older_game_gives_the_same_picture()
{
    let tiles = |layout: Layout| -> Vec<Tile> {
        let base = [RED, GREEN, BLUE, RED, GREEN, BLUE].into_iter().enumerate();
        let base = base.map(|(index, colour)| return Tile { layout, ..base_tile(index, colour) });
        return base.chain((0..6).map(|index| return Tile { layout, ..detail_tile(index, GREEN, 51) })).collect();
    };
    let older = read(&archive(&tiles(Layout::Legacy))).expect("map of the older game");
    assert_eq!((older.width, older.height), (32, 48));
    assert_eq!(older, read(&archive(&tiles(Layout::Enhanced))).expect("map"));
}

#[test]
fn a_tile_of_the_older_game_with_a_wrong_line_is_refused()
{
    let tile = Tile { layout: Layout::Legacy, ..base_tile(0, BLUE) };
    let mut stored = tile.resource();
    put(&mut stored, RECORD_AT + 0x56, &64u16.to_le_bytes());
    let mut bytes = noise(RESOURCE_HEADER, 99);
    bytes.extend_from_slice(&miniz_oxide::deflate::compress_to_vec(&stored, 6));
    bytes.resize(bytes.len().next_multiple_of(BLOCK_BYTES), 0);
    let error = read(&bytes).expect_err("a line that is too long");
    assert_eq!(
        error.to_string(),
        "map tile `minimap_0_0` has a size or pixel format the map cannot use"
    );
}

#[test]
fn a_missing_tile_is_named()
{
    let tiles: Vec<Tile> = (0..5).map(|index| return base_tile(index, BLUE)).collect();
    let error = read(&archive(&tiles)).expect_err("incomplete");
    assert_eq!(error.to_string(), "map tile `minimap_2_1` is not in `x64b.rpf`");
}

#[test]
fn an_archive_without_tiles_is_refused()
{
    let error = read(&noise(BLOCK_BYTES * 40, 5)).expect_err("no tiles");
    assert!(error.to_string().contains("holds no map tiles"), "{error}");
}

#[test]
fn a_damaged_tile_is_refused_by_name()
{
    let mut tile = base_tile(0, BLUE);
    tile.side = 4;
    let mut stored = tile.resource();
    // The record says one block; the graphics segment holds two.
    stored.extend_from_slice(&tile.block);
    let mut bytes = noise(RESOURCE_HEADER, 99);
    bytes.extend_from_slice(&miniz_oxide::deflate::compress_to_vec(&stored, 6));
    bytes.resize(bytes.len().next_multiple_of(BLOCK_BYTES), 0);
    let error = read(&bytes).expect_err("damaged");
    assert_eq!(
        error.to_string(),
        "map tile `minimap_0_0` does not inflate to its declared size"
    );
}

/// The owner's own archive: every tile is found, and the picture has land in
/// the middle and the open sea at its corners.
#[test]
fn the_installed_archive_gives_the_whole_map()
{
    use std::io::{Read, Seek, SeekFrom};

    let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_ROOT") else
    {
        eprintln!("gta_v map: skipped (SA_MOD_MANAGER_REAL_GTA_V_ROOT is not set)");
        return;
    };
    let path = std::path::Path::new(&root).join(MAP_ARCHIVE);
    let mut file = std::fs::File::open(&path).expect("archive");
    let size = file.metadata().expect("size").len();
    let mut bytes_read = 0usize;
    let image = read_map_image(size, &mut |offset, length| {
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = vec![0u8; length];
        file.read_exact(&mut bytes).ok()?;
        bytes_read += length;
        return Some(bytes);
    })
    .expect("map");
    eprintln!("gta_v map: {}x{}, {bytes_read} bytes read", image.width, image.height);
    assert_eq!((image.width, image.height), (2048, 3072));
    let corner = pixel(&image, 4, 4);
    for (x, y) in [(2043, 4), (4, 3067), (2043, 3067)]
    {
        assert_eq!(pixel(&image, x, y), corner, "open sea at {x},{y}");
    }
    // Mount Chiliad at world 500, 5600, from the shipped world bounds.
    assert_eq!(pixel(&image, 1055, 637)[..3], [30, 30, 30], "land");
    assert!(image.rgba.iter().skip(3).step_by(4).all(|alpha| return *alpha == 255));
}
