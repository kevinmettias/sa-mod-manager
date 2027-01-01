//! The textures of the world of GTA V, from the texture dictionaries (`.ytd`) of the game's
//! own install, in the layout of GTA V Enhanced noted in `docs/formats/gta-v-save.md`,
//! "What the archives of the Enhanced edition hold". A dictionary is read as the radar tiles
//! are, with a list of textures instead of one. Names are taken in small letters: a material
//! and a dictionary can write the same one differently.

use sa_mod_manager_world_scene::{PackedTexture, PixelForm};

use super::pixels::{PixelFormat, decode_blocks};
use super::resource::{SYSTEM_PAGE, TextureData, system_offset};
use crate::{read_u16_le, read_u32_le};

/// The first number of an unpacked texture dictionary of the Enhanced edition.
pub(super) const DICTIONARY: u32 = 0x4068_c308;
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
const LEVELS: usize = 0x22;
const DATA_POINTER: usize = 0x38;
/// The segment a texture's pixels lie in, and what of the pointer is the offset in it.
const GRAPHICS_SEGMENT: u32 = 6;
const OFFSET_IN_SEGMENT: u32 = 0x0fff_ffff;
/// How many textures one dictionary may hold, and the largest side of one.
const MOST_TEXTURES: usize = 4096;
const MOST_SIDE: u32 = 4096;
/// A texture is handed over no larger than this along a side. The sheets of whole districts
/// have up to this, and of the few larger ones nobody makes out more from above.
const LONGEST_SIDE: u32 = 1024;
/// How far a resource of the world may unpack. The largest dictionaries of the game have 73 MiB,
/// and the one with the sheets of its streets has 68.
pub const DICTIONARY_LIMIT: usize = 128 * 1024 * 1024;

/// How the pixels of a texture are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stored
{
    Blocks(PixelForm),
    /// One byte a pixel, which says how much black ink is there.
    Ink,
    /// Four bytes a pixel, red or blue first.
    Rgba,
    Bgra,
}

impl Stored
{
    /// The form a texture record's DXGI code names.
    fn from_code(code: u8) -> Option<Self>
    {
        return match code
        {
            71 | 72 => Some(Self::Blocks(PixelForm::Dxt1)),
            74 | 75 => Some(Self::Blocks(PixelForm::Dxt3)),
            77 | 78 => Some(Self::Blocks(PixelForm::Dxt5)),
            65 => Some(Self::Ink),
            28 | 29 => Some(Self::Rgba),
            87 | 91 => Some(Self::Bgra),
            _ => None,
        };
    }

    /// The bytes of one of the units that a record counts: a block, or a pixel.
    fn unit(self) -> usize
    {
        return match self
        {
            Self::Blocks(PixelForm::Dxt1) => 8,
            Self::Blocks(_) => 16,
            Self::Ink => 1,
            Self::Rgba | Self::Bgra => 4,
        };
    }

    fn bytes_of(self, [width, height]: [u32; 2]) -> usize
    {
        return match self
        {
            Self::Blocks(form) => form.bytes_of(width, height),
            Self::Ink => PixelForm::Bgra.bytes_of(width, height) / 4,
            Self::Rgba | Self::Bgra => PixelForm::Bgra.bytes_of(width, height),
        };
    }
}

/// What a texture record says, before its pixels are read.
struct TextureInfo
{
    name: String,
    sides: [u32; 2],
    stored: Stored,
    /// How many sizes there are, each half as large as the one before, one behind the other.
    levels: u32,
    /// The bytes of all of them, and where they begin in the graphics segment.
    bytes: usize,
    data_start: usize,
}

impl TextureInfo
{
    fn side_of(&self, level: u32) -> [u32; 2]
    {
        return self.sides.map(|side| return side.checked_shr(level).unwrap_or(0).max(1));
    }
}

/// How much of an unpacked dictionary says what is in it; the pixels come behind that.
/// `None` for anything else. From its beginning alone this is how much more has to be unpacked
/// to tell: the count of its pages can lie behind the first one.
pub(super) fn bytes_of_list(bytes: &[u8]) -> Option<usize>
{
    if read_u32_le(bytes, 0)? != DICTIONARY
    {
        return None;
    }
    let count_at = system_offset(bytes, PAGES_POINTER)?.checked_add(PAGES_COUNT)?;
    let Some(pages) = bytes.get(count_at) else
    {
        return count_at.checked_add(1)?.checked_next_multiple_of(SYSTEM_PAGE);
    };
    return Some(usize::from((*pages).max(1)).saturating_mul(SYSTEM_PAGE));
}

/// The names of the textures of a dictionary and how many pixels each has, from as much of it
/// as [`bytes_of_list`] says.
pub(super) fn listed_textures(bytes: &[u8]) -> Vec<(String, u32)>
{
    return infos(bytes).map(|info| return (info.name, info.sides[0].saturating_mul(info.sides[1]))).collect();
}

fn infos(bytes: &[u8]) -> impl Iterator<Item = TextureInfo>
{
    let list = if read_u32_le(bytes, 0) == Some(DICTIONARY) { system_offset(bytes, TEXTURE_LIST) } else { None };
    let count = usize::from(read_u16_le(bytes, TEXTURE_COUNT).unwrap_or(0)).min(MOST_TEXTURES);
    return (0..count).filter_map(move |number| return info_at(bytes, system_offset(bytes, list?.checked_add(number.checked_mul(8)?)?)?));
}

/// Take just the requested sheets out of an unpacked dictionary, of which `read` gives so many
/// bytes from a place on: a large one has seventy megabytes, and a sheet less than one. `wanted`
/// gets names in small letters, and sizes with a side longer than `longest` are left out where
/// there are others.
#[must_use]
pub fn packed_textures(read: &mut dyn FnMut(usize, usize) -> Option<Vec<u8>>, wanted: &mut dyn FnMut(&str) -> bool, longest: Option<u32>) -> Vec<PackedTexture>
{
    let mut list = read(0, SYSTEM_PAGE).unwrap_or_default();
    let graphics = loop
    {
        match bytes_of_list(&list)
        {
            None => return Vec::new(),
            Some(length) if length <= list.len() => break length,
            Some(length) =>
            {
                let longer = read(0, length).unwrap_or_default();
                if longer.len() <= list.len()
                {
                    return Vec::new();
                }
                list = longer;
            }
        }
    };
    let found = infos(&list).filter(|info| return wanted(&info.name));
    return found.filter_map(|info| return packed_at(&mut |start, length| return read(graphics.checked_add(start)?, length), info, longest.unwrap_or(LONGEST_SIDE))).collect();
}

/// A texture in all of its sizes that are not larger than `longest`, or the smallest one.
/// `read` gives bytes of the pixels.
fn packed_at(read: &mut dyn FnMut(usize, usize) -> Option<Vec<u8>>, info: TextureInfo, longest: u32) -> Option<PackedTexture>
{
    let skipped = (0..info.levels).find(|level| return info.side_of(*level).into_iter().all(|side| return side <= longest.min(LONGEST_SIDE))).unwrap_or(info.levels.saturating_sub(1));
    let before: usize = (0..skipped).map(|level| return info.stored.bytes_of(info.side_of(level))).sum();
    let length = info.bytes.checked_sub(before)?;
    let data = read(info.data_start.checked_add(before)?, length).filter(|data| return data.len() == length)?;
    let mut left = data.as_slice();
    let is_foam = is_beach_foam(&info.name);
    let (form, is_open) = match info.stored
    {
        Stored::Blocks(form) if !is_foam => (form, form != PixelForm::Dxt1),
        _ => (PixelForm::Bgra, true),
    };
    let mut sizes = Vec::new();
    for level in skipped..info.levels
    {
        let sides = info.side_of(level);
        let Some((own, rest)) = left.split_at_checked(info.stored.bytes_of(sides)) else
        {
            break;
        };
        left = rest;
        match info.stored
        {
            Stored::Blocks(stored) if is_foam =>
            {
                // The smaller ones are made from this one where somebody wants them.
                sizes.push(foam(stored, sides, own)?);
                break;
            }
            Stored::Blocks(_) | Stored::Bgra => sizes.push(own.to_vec()),
            Stored::Rgba => sizes.push(with_blue_first(own.to_vec())),
            Stored::Ink => sizes.push(own.iter().flat_map(|ink| return [0, 0, 0, *ink]).collect()),
        }
    }
    let [width, height] = info.side_of(skipped);
    return (!sizes.is_empty()).then_some(PackedTexture { name: info.name, width, height, form, is_open, sizes });
}

/// A drawable can carry its own diffuse sheets in its shader group: the ones in the first of
/// these lists. The others are those of the drawables beside it in the same resource.
/// Its system pages vary in size. Locate the page-aligned graphics segment
/// from the last mip of all of them, counting all formats including palettes. Only accept a
/// layout with a nonempty last block and zero padding after it.
pub(super) fn embedded_textures(bytes: &[u8], dictionaries: &[usize], wanted: &dyn Fn(&str) -> bool) -> Option<Vec<PackedTexture>>
{
    let mut selected = Vec::new();
    let mut end = 0;
    let mut last_record = 0;
    for (place, dictionary) in dictionaries.iter().enumerate()
    {
        let header = bytes.get(*dictionary..)?;
        if read_u32_le(header, 0)? != DICTIONARY
        {
            return None;
        }
        let list = system_offset(header, TEXTURE_LIST)?;
        let count = usize::from(read_u16_le(header, TEXTURE_COUNT)?);
        if count == 0 || count > MOST_TEXTURES
        {
            return None;
        }
        last_record = last_record.max(*dictionary).max(list.checked_add(count.checked_mul(8)?)?);
        for number in 0..count
        {
            let at = system_offset(bytes, list.checked_add(number.checked_mul(8)?)?)?;
            let record = bytes.get(at..)?;
            let pointer = read_u32_le(record, DATA_POINTER)?;
            if pointer >> 28 != GRAPHICS_SEGMENT
            {
                return None;
            }
            let start = usize::try_from(pointer & OFFSET_IN_SEGMENT).ok()?;
            let size = read_u32_le(record, BLOCK_COUNT)?.checked_mul(read_u32_le(record, BLOCK_BYTES)?)?;
            end = end.max(start.checked_add(usize::try_from(size).ok()?)?);
            last_record = last_record.max(at.checked_add(DATA_POINTER + 8)?);
            if place == 0
                && let Some(info) = info_at(bytes, at)
                && wanted(&info.name)
            {
                selected.push(info);
            }
        }
    }
    if selected.is_empty()
    {
        return None;
    }
    let used = bytes.iter().rposition(|byte| return *byte != 0)?.checked_add(1)?;
    let graphics = used.checked_sub(end)?.div_ceil(SYSTEM_PAGE).checked_mul(SYSTEM_PAGE)?;
    if graphics < last_record || graphics.checked_add(end)? > bytes.len() || graphics.checked_add(end)?.checked_sub(used)? >= 16
    {
        return None;
    }
    let mut pixels = |start: usize, length: usize| {
        let start = graphics.checked_add(start)?;
        return Some(bytes.get(start..start.checked_add(length)?)?.to_vec());
    };
    return selected.into_iter().map(|info| return packed_at(&mut pixels, info, LONGEST_SIDE)).collect();
}

fn info_at(bytes: &[u8], record_at: usize) -> Option<TextureInfo>
{
    let record = bytes.get(record_at..)?;
    let name_at = system_offset(record, NAME_POINTER)?;
    let name_bytes = bytes.get(name_at..)?.split(|byte| return *byte == 0).next()?;
    let name = String::from_utf8_lossy(name_bytes).to_ascii_lowercase();
    let sides = [u32::from(read_u16_le(record, WIDTH)?), u32::from(read_u16_le(record, HEIGHT)?)];
    let stored = Stored::from_code(*record.get(FORMAT)?)?;
    let is_whole = |side: &u32| return matches!(stored, Stored::Blocks(_)) && side.checked_rem(4) != Some(0);
    if sides.iter().any(|side| return *side == 0 || *side > MOST_SIDE) || sides.iter().any(is_whole)
    {
        return None;
    }
    let told_units = usize::try_from(read_u32_le(record, BLOCK_COUNT)?).ok()?;
    let told_bytes = usize::try_from(read_u32_le(record, BLOCK_BYTES)?).ok()?;
    let largest = stored.bytes_of(sides);
    // The count covers the smaller sizes behind the largest one too.
    let bytes = told_units.checked_mul(told_bytes).filter(|bytes| return told_bytes == stored.unit() && (largest..=DICTIONARY_LIMIT).contains(bytes))?;
    let pointer = read_u32_le(record, DATA_POINTER)?;
    if pointer >> 28 != GRAPHICS_SEGMENT
    {
        return None;
    }
    let data_start = usize::try_from(pointer & OFFSET_IN_SEGMENT).ok()?;
    let levels = u32::from(*record.get(LEVELS)?).clamp(1, MOST_SIDE.ilog2().saturating_add(1));
    return Some(TextureInfo { name, sides, stored, levels, bytes, data_start });
}

fn is_beach_foam(name: &str) -> bool
{
    return name == "bj_beachfoam01" || name == "bj_beachfoam01_lod";
}

fn with_blue_first(mut pixels: Vec<u8>) -> Vec<u8>
{
    for pixel in pixels.as_chunks_mut::<4>().0
    {
        pixel.swap(0, 2);
    }
    return pixels;
}

/// Terrain foam stores its mask in red. Preserve the texture's own coverage as well for
/// distant sheets with a separate alpha channel.
fn foam(stored: PixelForm, [width, height]: [u32; 2], data: &[u8]) -> Option<Vec<u8>>
{
    let format = match stored
    {
        PixelForm::Dxt1 => PixelFormat::Bc1,
        PixelForm::Dxt5 => PixelFormat::Bc3,
        PixelForm::Dxt3 | PixelForm::Bgra => return None,
    };
    let (width, height) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
    let mut pixels = decode_blocks(&TextureData { width, height, format, blocks: data.to_vec() })?;
    for [red, _, _, alpha] in pixels.as_chunks_mut::<4>().0
    {
        *alpha = u8::try_from(u16::from(*alpha).saturating_mul(u16::from(*red)) / 255).unwrap_or(u8::MAX);
    }
    return Some(with_blue_first(pixels));
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
pub(super) mod tests
{
    use super::*;

    const RECORD: usize = 0x80;

    /// The sheets of a dictionary that lies there as a whole.
    pub(in super::super) fn packed_textures_in_bytes(bytes: &[u8], wanted: &mut dyn FnMut(&str) -> bool, longest: Option<u32>) -> Vec<PackedTexture>
    {
        let mut read = |start: usize, length: usize| return Some(bytes.get(start..)?.iter().take(length).copied().collect());
        return packed_textures(&mut read, wanted, longest);
    }

    /// An unpacked dictionary of one 4 by 4 texture of one red BC1 block, `name` inside.
    pub(in super::super) fn dictionary(name: &str) -> Vec<u8>
    {
        let mut bytes = vec![0u8; SYSTEM_PAGE];
        let mut put = |at: usize, value: u32| bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(0, DICTIONARY);
        put(4, 1);
        put(PAGES_POINTER, 0x5000_0100);
        put(0x108, 1);
        put(TEXTURE_LIST, 0x5000_0040);
        put(TEXTURE_COUNT, 1);
        put(0x40, 0x5000_0080);
        put(RECORD + NAME_POINTER, 0x5000_0200);
        put(RECORD + BLOCK_COUNT, 1);
        put(RECORD + BLOCK_BYTES, 8);
        put(RECORD + WIDTH, 4 | 4 << 16);
        put(RECORD + DATA_POINTER, 0x6000_0000);
        bytes[RECORD + FORMAT] = 71;
        bytes[RECORD + LEVELS] = 1;
        bytes[0x200..0x200 + name.len()].copy_from_slice(name.as_bytes());
        // One BC1 block: colour 0 red (0xF800), colour 1 black, every pixel the first.
        bytes.extend([0x00, 0xF8, 0x00, 0x00, 0, 0, 0, 0]);
        return bytes;
    }

    /// The same with a texture of other sides, form and sizes, with these bytes as its pixels.
    fn with(sides: [u16; 2], (code, unit): (u8, u32), levels: u8, pixels: &[u8]) -> Vec<u8>
    {
        let mut bytes = dictionary("Sheet");
        bytes.truncate(SYSTEM_PAGE);
        bytes[RECORD + WIDTH..RECORD + WIDTH + 2].copy_from_slice(&sides[0].to_le_bytes());
        bytes[RECORD + HEIGHT..RECORD + HEIGHT + 2].copy_from_slice(&sides[1].to_le_bytes());
        bytes[RECORD + FORMAT] = code;
        bytes[RECORD + LEVELS] = levels;
        bytes[RECORD + BLOCK_COUNT..RECORD + BLOCK_COUNT + 4].copy_from_slice(&(pixels.len() as u32 / unit).to_le_bytes());
        bytes[RECORD + BLOCK_BYTES..RECORD + BLOCK_BYTES + 4].copy_from_slice(&unit.to_le_bytes());
        bytes.extend_from_slice(pixels);
        return bytes;
    }

    fn only(bytes: &[u8]) -> PackedTexture
    {
        let mut found = packed_textures_in_bytes(bytes, &mut |name| return name == "sheet", None);
        assert_eq!(found.len(), 1);
        return found.remove(0);
    }

    #[test]
    fn a_texture_is_handed_over_as_it_is_packed_with_its_smaller_sizes()
    {
        let pixels: Vec<u8> = [[1; 8]; 4].concat().into_iter().chain([2; 8]).collect();
        let texture = only(&with([8, 8], (71, 8), 2, &pixels));
        assert_eq!((texture.width, texture.height, texture.form, texture.is_open), (8, 8, PixelForm::Dxt1, false));
        assert_eq!(texture.sizes, [vec![1; 32], vec![2; 8]]);
        let bytes = with([8, 8], (71, 8), 2, &pixels);
        let small = packed_textures_in_bytes(&bytes, &mut |_| return true, Some(4));
        assert_eq!((small[0].width, small[0].sizes.as_slice()), (4, [vec![2; 8]].as_slice()), "more is not wanted");
        assert_eq!(bytes_of_list(&bytes), Some(SYSTEM_PAGE));
        assert_eq!(listed_textures(&bytes[..SYSTEM_PAGE]), [("sheet".to_string(), 64)], "without its pixels");
    }

    #[test]
    fn a_very_large_texture_begins_with_a_smaller_size()
    {
        let sizes = [2048 * 1024 / 2, 1024 * 512 / 2];
        let pixels: Vec<u8> = vec![1; sizes[0]].into_iter().chain(vec![2; sizes[1]]).collect();
        let texture = only(&with([2048, 1024], (71, 8), 2, &pixels));
        assert_eq!((texture.width, texture.height, texture.sizes.len()), (1024, 512, 1));
        assert!(texture.sizes[0].iter().all(|byte| return *byte == 2));
        let alone = only(&with([2048, 1024], (71, 8), 1, &pixels[..sizes[0]]));
        assert_eq!(alone.width, 2048, "there is no other");
    }

    #[test]
    fn plain_pixels_come_with_blue_first_and_ink_is_black()
    {
        assert_eq!(only(&with([1, 1], (28, 4), 1, &[1, 2, 3, 4])).sizes, [[3, 2, 1, 4]]);
        assert_eq!(only(&with([1, 1], (87, 4), 1, &[1, 2, 3, 4])).sizes, [[1, 2, 3, 4]]);
        let marks = only(&with([2, 1], (65, 1), 1, &[127, 9]));
        assert_eq!((marks.form, marks.is_open, marks.sizes), (PixelForm::Bgra, true, vec![vec![0, 0, 0, 127, 0, 0, 0, 9]]));
        assert_eq!(only(&with([4, 4], (74, 16), 1, &[5; 16])).form, PixelForm::Dxt3);
    }

    #[test]
    fn beach_foam_is_a_mask()
    {
        let mut foam = dictionary("BJ_BeachFoam01");
        foam[SYSTEM_PAGE + 4] = 1;
        let packed = packed_textures_in_bytes(&foam, &mut |_| return true, None);
        assert!(packed[0].is_open);
        assert_eq!(&packed[0].sizes[0][..8], &[0, 0, 0, 0, 0, 0, 255, 255]);
    }

    #[test]
    fn a_drawables_own_dictionary_may_have_more_than_one_system_page()
    {
        let mut data = dictionary("Plaza");
        let header = data[0..0x40].to_vec();
        data[0..0x40].fill(0);
        data[0x300..0x340].copy_from_slice(&header);
        let pixel = data.split_off(SYSTEM_PAGE);
        data.resize(3 * SYSTEM_PAGE, 0);
        data.extend_from_slice(&pixel);
        data.resize(4 * SYSTEM_PAGE, 0);
        let textures = embedded_textures(&data, &[0x300], &|name| return name == "plaza").expect("local sheet");
        assert_eq!(textures[0].sizes, [pixel]);
        data[3 * SYSTEM_PAGE + 400] = 1;
        assert!(embedded_textures(&data, &[0x300], &|_| return true).is_none(), "unknown segment layout");
    }

    #[test]
    fn anything_that_is_no_dictionary_has_no_texture()
    {
        let all = |bytes: &[u8]| return packed_textures_in_bytes(bytes, &mut |_| return true, None).len();
        assert_eq!((all(&[]), all(&dictionary("x"))), (0, 1));
        let mut other = dictionary("x");
        other[0] = 0;
        assert!(all(&other) == 0 && bytes_of_list(&other).is_none());
        // A record that names a format the map reader does not know is left out.
        let mut unknown = dictionary("x");
        unknown[RECORD + FORMAT] = 0x5a;
        assert_eq!(all(&unknown), 0);
        let mut cut = dictionary("x");
        cut.truncate(SYSTEM_PAGE + 4);
        assert_eq!(all(&cut), 0, "its pixels are not all there");
    }
}
