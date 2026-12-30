//! The textures of the world of GTA V, from the texture dictionaries (`.ytd`) of the game's
//! own install, in the layout of GTA V Enhanced noted in `docs/formats/gta-v-save.md`,
//! "What the archives of the Enhanced edition hold". A dictionary is read as the radar tiles
//! are, with a list of textures instead of one.

use miniz_oxide::inflate::decompress_to_vec_with_limit;

use super::pixels::{PixelFormat, decode_blocks};
use super::placements::{MAP_FILE, Placement, placements_in};
use super::resource::{RESOURCE_HEADER, SYSTEM_PAGE, TextureData, inflate_prefix, system_offset};
use crate::{read_u16_le, read_u32_le};

/// The first number of an unpacked texture dictionary of the Enhanced edition, and the one
/// after it that every resource has.
const DICTIONARY: u32 = 0x4068_c308;
/// Where the list of textures is, and how many it holds.
const TEXTURE_LIST: usize = 0x30;
const TEXTURE_COUNT: usize = 0x38;
/// Where the pages of the system segment are described: the number of pages is the byte at
/// 8 after the pointer.
const PAGES_POINTER: usize = 0x08;
const PAGES_COUNT: usize = 0x08;
/// Fields of one texture record of the Enhanced edition.
const NAME_POINTER: usize = 0x28;
const BLOCK_COUNT: usize = 0x08;
const BLOCK_BYTES: usize = 0x0c;
const WIDTH: usize = 0x18;
const HEIGHT: usize = 0x1a;
const FORMAT: usize = 0x1f;
const DATA_POINTER: usize = 0x38;
/// The segment a texture's pixels lie in, and what of the pointer is the offset in it.
const GRAPHICS_SEGMENT: u32 = 6;
const OFFSET_IN_SEGMENT: u32 = 0x0fff_ffff;
/// The side of a block of pixels the formats are made of.
const BLOCK_SIDE: usize = 4;
/// How many textures one dictionary may hold, and the largest side of one.
const MOST_TEXTURES: usize = 4096;
const MOST_SIDE: usize = 4096;
/// How much of an archive is looked at in one go, a multiple of the 512 bytes a resource
/// starts on, and how much of one resource is read.
const CHUNK: usize = 4 * 1024 * 1024;
const MOST_PACKED: usize = 8 * 1024 * 1024;
const MOST_INFLATED: usize = 8 * 1024 * 1024;

/// One texture of the world: its name, its size and its pixels as red, green, blue and alpha,
/// row by row from the upper left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldTexture
{
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// Which dictionary of the scan it was found in, counting from 0; 0 for a single dictionary
    /// read by itself.
    pub dictionary: u32,
    /// The blocks of its largest level as the game keeps them, and their form.
    pub packed: Vec<u8>,
    pub form: BlockForm,
    /// The 512-byte block of the archive where its dictionary resource lies; 0 for a dictionary
    /// read by itself.
    pub block: u64,
}

/// How the blocks of a texture are packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockForm
{
    /// Four by four pixels in eight bytes.
    Bc1,
    /// The same in sixteen bytes, with how solid each pixel is.
    Bc3,
}

/// What a texture record says, before its pixels are read.
struct TextureInfo
{
    name: String,
    width: usize,
    height: usize,
    format: PixelFormat,
    level_bytes: usize,
    data_start: usize,
}

/// The textures of one texture dictionary, unpacked. Anything that does not read as a texture
/// of the Enhanced edition is left out.
#[must_use]
pub fn read_texture_dictionary(bytes: &[u8]) -> Vec<WorldTexture>
{
    let mut found = Vec::new();
    for (graphics, info) in textures_of(bytes)
    {
        if let Some(texture) = decode(bytes, graphics, info, 0, 0)
        {
            found.push(texture);
        }
    }
    return found;
}

/// Read from one archive every texture whose name `wanted` lets through, each decoded once.
/// The archive is scanned block by block: the index is not needed, and a stream of any deflate
/// kind is taken, as for the radar tiles (where the test is stricter, because a tile is looked
/// for by one texture and here every dictionary may be wanted).
#[must_use]
pub fn read_archive_textures(archive_size: u64, read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>, wanted: &mut dyn FnMut(&str) -> bool) -> Vec<WorldTexture>
{
    let mut found = Vec::new();
    let mut dictionary = 0u32;
    scan_dictionaries(archive_size, read, &mut |block, bytes| {
        for (graphics, info) in textures_of(bytes)
        {
            if wanted(&info.name)
                && let Some(texture) = decode(bytes, graphics, info, dictionary, block)
            {
                found.push(texture);
            }
        }
        dictionary = dictionary.saturating_add(1);
    });
    return found;
}

/// The names of every texture in the dictionaries of an archive, without their pixels.
#[must_use]
pub fn read_archive_texture_names(archive_size: u64, read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>) -> Vec<String>
{
    let mut found = Vec::new();
    scan_dictionaries(archive_size, read, &mut |_, bytes| {
        for (_, info) in textures_of(bytes)
        {
            found.push(info.name);
        }
    });
    return found;
}

/// Give every unpacked texture dictionary of the archive to `visit`, one after the other.
fn scan_dictionaries(archive_size: u64, read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>, visit: &mut dyn FnMut(u64, &[u8]))
{
    let mut base = 0u64;
    while base < archive_size
    {
        let Some(chunk) = read(base, CHUNK + 1024) else
        {
            break;
        };
        let mut at = 0usize;
        while at.saturating_add(512) <= chunk.len().min(CHUNK)
        {
            let head = chunk.get(at.saturating_add(RESOURCE_HEADER)..at.saturating_add(512)).map_or_else(Vec::new, |raw| return prefix(raw, 0x20));
            let kind = read_u32_le(&head, 0);
            let version = read_u32_le(&head, 4);
            if kind == Some(DICTIONARY) && version == Some(1)
                && let Some(packed) = read(base.saturating_add(at as u64).saturating_add(RESOURCE_HEADER as u64), MOST_PACKED)
                && let Ok(bytes) = decompress_to_vec_with_limit(&packed, MOST_INFLATED)
            {
                visit(base.saturating_add(at as u64), &bytes);
            }
            at = at.saturating_add(512);
        }
        base = base.saturating_add(CHUNK as u64);
    }
}

/// The first number of an unpacked map file resource of the Enhanced edition.
const MAP_RESOURCE: u32 = 0x4069_b018;

/// A texture found by the one scan of an archive: its name, and the 512-byte block where its
/// dictionary resource lies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextureAt
{
    pub name: String,
    pub block: u64,
}

/// What one pass over an archive finds: the things and parking places that its map files
/// place, and the names of all textures in its dictionaries, each once.
#[derive(Default)]
pub struct ArchiveScan
{
    pub placements: Vec<Placement>,
    pub textures: Vec<TextureAt>,
}

/// Scan an archive once, block by block: map files give what they place, dictionaries the
/// names of their textures (no pixels are decoded here), and every other kind of data is
/// passed over.
#[must_use]
pub fn scan_archive(archive_size: u64, read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>) -> ArchiveScan
{
    let mut scan = ArchiveScan::default();
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut base = 0u64;
    while base < archive_size
    {
        let Some(chunk) = read(base, CHUNK + 1024) else
        {
            break;
        };
        let mut at = 0usize;
        while at.saturating_add(512) <= chunk.len().min(CHUNK)
        {
            let head = chunk.get(at.saturating_add(RESOURCE_HEADER)..at.saturating_add(512)).map_or_else(Vec::new, |raw| return prefix(raw, 0x20));
            let kind = read_u32_le(&head, 0);
            let block = base.saturating_add(at as u64);
            if matches!(kind, Some(DICTIONARY | MAP_RESOURCE)) && read_u32_le(&head, 4) == Some(1)
                && let Some(packed) = read(block.saturating_add(RESOURCE_HEADER as u64), MOST_PACKED)
                && let Ok(bytes) = decompress_to_vec_with_limit(&packed, MOST_INFLATED)
            {
                if kind == Some(MAP_RESOURCE)
                {
                    scan.placements.extend(placements_in(&bytes));
                }
                else
                {
                    for (_, info) in textures_of(&bytes)
                    {
                        let lower = info.name.to_ascii_lowercase();
                        if seen.insert(lower)
                        {
                            scan.textures.push(TextureAt { name: info.name, block });
                        }
                    }
                }
            }
            at = at.saturating_add(512);
        }
        base = base.saturating_add(CHUNK as u64);
    }
    return scan;
}

/// Read the textures named by `wanted` from the dictionary resource on the 512-byte `block`
/// of an archive, as the archive scan meets it.
#[must_use]
pub fn textures_in_dictionary_at(archive_size: u64, read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>, block: u64, wanted: &mut dyn FnMut(&str) -> bool) -> Vec<WorldTexture>
{
    if block >= archive_size
    {
        return Vec::new();
    }
    let Some(packed) = read(block.saturating_add(RESOURCE_HEADER as u64), MOST_PACKED) else
    {
        return Vec::new();
    };
    let Ok(bytes) = decompress_to_vec_with_limit(&packed, MOST_INFLATED) else
    {
        return Vec::new();
    };
    return textures_of(&bytes)
        .into_iter()
        .filter(|(_, info)| return wanted(&info.name))
        .filter_map(|(graphics, info)| return decode(&bytes, graphics, info, 0, block))
        .collect();
}

fn prefix(packed: &[u8], limit: usize) -> Vec<u8>
{
    return inflate_prefix(packed, limit);
}

/// The textures of one unpacked dictionary that read as such, each with where the graphics
/// segment its pixels are cut from begins.
fn textures_of(bytes: &[u8]) -> Vec<(usize, TextureInfo)>
{
    let mut found = Vec::new();
    if read_u32_le(bytes, 0).unwrap_or(0) != DICTIONARY
    {
        return found;
    }
    let Some(list) = system_offset(bytes, TEXTURE_LIST) else
    {
        return found;
    };
    let count = usize::from(read_u16_le(bytes, TEXTURE_COUNT).unwrap_or(0)).min(MOST_TEXTURES);
    let pages = system_offset(bytes, PAGES_POINTER).and_then(|at| return bytes.get(at.checked_add(PAGES_COUNT)?)).copied().unwrap_or(1);
    let graphics = usize::from(pages.max(1)).saturating_mul(SYSTEM_PAGE);
    let graphics_len = bytes.len().saturating_sub(graphics);
    for record_at in (0..count).filter_map(|number| return system_offset(bytes, list.checked_add(number.checked_mul(8)?)?))
    {
        if let Some(info) = info_at(bytes, record_at)
            && info.data_start.checked_add(info.level_bytes).is_some_and(|end| return end <= graphics_len)
        {
            found.push((graphics, info));
        }
    }
    return found;
}

fn info_at(bytes: &[u8], record_at: usize) -> Option<TextureInfo>
{
    let record = bytes.get(record_at..)?;
    let name_at = system_offset(record, NAME_POINTER)?;
    let name_bytes = bytes.get(name_at..)?.split(|byte| return *byte == 0).next()?;
    let name = String::from_utf8_lossy(name_bytes).to_string();
    let width = usize::from(read_u16_le(record, WIDTH)?);
    let height = usize::from(read_u16_le(record, HEIGHT)?);
    if width == 0 || height == 0 || width % BLOCK_SIDE != 0 || height % BLOCK_SIDE != 0 || width > MOST_SIDE || height > MOST_SIDE
    {
        return None;
    }
    let format = PixelFormat::from_code(record.get(FORMAT).copied()?)?;
    let told_blocks = usize::try_from(read_u32_le(record, BLOCK_COUNT)?).ok()?;
    let told_bytes = usize::try_from(read_u32_le(record, BLOCK_BYTES)?).ok()?;
    let blocks = width.checked_div(BLOCK_SIDE)?.checked_mul(height.checked_div(BLOCK_SIDE)?)?;
    let level_bytes = blocks.checked_mul(format.block_bytes())?;
    // The count of blocks covers the smaller levels after the largest one too.
    if told_bytes != format.block_bytes() || told_blocks < blocks
    {
        return None;
    }
    let pointer = read_u32_le(record, DATA_POINTER)?;
    if pointer >> 28 != GRAPHICS_SEGMENT
    {
        return None;
    }
    let data_start = usize::try_from(pointer & OFFSET_IN_SEGMENT).ok()?;
    return Some(TextureInfo { name, width, height, format, level_bytes, data_start });
}

fn decode(bytes: &[u8], graphics: usize, info: TextureInfo, dictionary: u32, block: u64) -> Option<WorldTexture>
{
    let start = graphics.checked_add(info.data_start)?;
    let packed = bytes.get(start..start.checked_add(info.level_bytes)?)?.to_vec();
    let form = match info.format
    {
        PixelFormat::Bc1 => BlockForm::Bc1,
        PixelFormat::Bc3 => BlockForm::Bc3,
    };
    let rgba = decode_blocks(&TextureData { width: info.width, height: info.height, format: info.format, blocks: packed.clone() })?;
    return Some(WorldTexture { name: info.name, width: info.width as u32, height: info.height as u32, rgba, dictionary, packed, form, block });
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// An unpacked dictionary of one 4 by 4 texture of one red BC1 block, `name` inside.
    fn dictionary(name: &str) -> Vec<u8>
    {
        let mut bytes = vec![0u8; SYSTEM_PAGE + 8];
        bytes[0..4].copy_from_slice(&DICTIONARY.to_le_bytes());
        bytes[4..8].copy_from_slice(&1_u32.to_le_bytes());
        bytes[PAGES_POINTER..PAGES_POINTER + 4].copy_from_slice(&0x5000_0100_u32.to_le_bytes());
        bytes[0x108] = 1;
        bytes[TEXTURE_LIST..TEXTURE_LIST + 4].copy_from_slice(&0x5000_0040_u32.to_le_bytes());
        bytes[TEXTURE_COUNT..TEXTURE_COUNT + 2].copy_from_slice(&1_u16.to_le_bytes());
        bytes[0x40..0x44].copy_from_slice(&0x5000_0080_u32.to_le_bytes());
        let record = 0x80;
        bytes[record + NAME_POINTER..record + NAME_POINTER + 4].copy_from_slice(&0x5000_0200_u32.to_le_bytes());
        bytes[record + BLOCK_COUNT..record + BLOCK_COUNT + 4].copy_from_slice(&1_u32.to_le_bytes());
        bytes[record + BLOCK_BYTES..record + BLOCK_BYTES + 4].copy_from_slice(&8_u32.to_le_bytes());
        bytes[record + WIDTH..record + WIDTH + 2].copy_from_slice(&4_u16.to_le_bytes());
        bytes[record + HEIGHT..record + HEIGHT + 2].copy_from_slice(&4_u16.to_le_bytes());
        bytes[record + FORMAT] = 0x47;
        bytes[record + DATA_POINTER..record + DATA_POINTER + 4].copy_from_slice(&0x6000_0000_u32.to_le_bytes());
        bytes[0x200..0x200 + name.len()].copy_from_slice(name.as_bytes());
        // One BC1 block: colour 0 red (0xF800), colour 1 black, every pixel the first.
        bytes[SYSTEM_PAGE..SYSTEM_PAGE + 8].copy_from_slice(&[0x00, 0xF8, 0x00, 0x00, 0, 0, 0, 0]);
        return bytes;
    }

    #[test]
    fn a_texture_of_a_dictionary_is_read_with_its_pixels()
    {
        let found = read_texture_dictionary(&dictionary("hw1_01_superlod"));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].width, found[0].height), ("hw1_01_superlod", 4, 4));
        assert!(found[0].rgba.chunks_exact(4).all(|pixel| return pixel == [255, 0, 0, 255]), "{:?}", &found[0].rgba[..8]);
    }

    #[test]
    fn anything_that_is_no_dictionary_has_no_texture()
    {
        assert!(read_texture_dictionary(&[]).is_empty());
        let mut other = dictionary("x");
        other[0] = 0;
        assert!(read_texture_dictionary(&other).is_empty());
        // A record that names a format the map reader does not know is left out.
        let mut unknown = dictionary("x");
        unknown[0x80 + FORMAT] = 0x5a;
        assert!(read_texture_dictionary(&unknown).is_empty());
    }

    #[test]
    fn an_archive_is_scanned_for_the_textures_that_are_wanted()
    {
        // A stored deflate stream of the dictionary, on the third 512-byte block.
        let packed = miniz_oxide::deflate::compress_to_vec(&dictionary("wanted"), 6);
        let mut archive = vec![0xAAu8; 512 * 3];
        archive.extend_from_slice(&[0x55; 16]);
        archive.extend_from_slice(&packed);
        archive.resize(512 * 3 + (((16 + packed.len()) + 511) / 512) * 512, 0);
        let size = archive.len() as u64;
        let mut read = |offset: u64, length: usize| {
            let start = usize::try_from(offset).ok()?;
            let end = start.checked_add(length)?.min(archive.len());
            return archive.get(start..end).map(<[u8]>::to_vec);
        };
        let found = read_archive_textures(size, &mut read, &mut |name| return name == "wanted");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "wanted");
        let none = read_archive_textures(size, &mut read, &mut |_| return false);
        assert!(none.is_empty());
        assert_eq!(read_archive_texture_names(size, &mut read), ["wanted"]);
    }
}
