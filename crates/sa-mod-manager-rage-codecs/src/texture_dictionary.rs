//! WTD texture dictionaries: the texture table in an RSC5 resource's virtual
//! segment.

use crate::resource::ResourceReader;
use crate::texture_pixels::PixelFormat;
use crate::{CodecError, FileSource, read_u16, read_u32, text_until_nul, to_usize};

/// The resource type of a texture dictionary.
pub(crate) const RESOURCE_KIND: u32 = 8;
/// Larger than any texture table; pixel data lies in the other segment.
const MAX_VIRTUAL_BYTES: u64 = 4 * 1024 * 1024;
const VIRTUAL_POINTER: u32 = 5;
const PHYSICAL_POINTER: u32 = 6;
const NAME_PREFIX: &str = "pack:/";
const NAME_SUFFIX: &str = ".dds";

/// One texture and where its largest level lies in the inflated resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texture
{
    /// The lowercase name without the `pack:/` prefix and `.dds` suffix.
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
    /// Bytes from one pixel row to the next (uncompressed formats).
    pub stride: u32,
    pub data_offset: u64,
    /// How many sizes it has, each half as wide and high as the one before, one after the
    /// other in the data.
    pub levels: u8,
}

/// Read a dictionary's textures. A texture in a format the map never uses is
/// left out, so one foreign texture does not hide the others.
pub fn read_textures<S: FileSource>(
    reader: &mut ResourceReader<'_, S>,
) -> Result<Vec<Texture>, CodecError>
{
    let header = reader.header();
    if header.kind != RESOURCE_KIND || header.virtual_bytes > MAX_VIRTUAL_BYTES
    {
        return Err(CodecError::new(format!(
            "resource type {} is not a texture dictionary",
            header.kind
        )));
    }
    let length = usize::try_from(header.virtual_bytes).unwrap_or(0);
    let mut segment = vec![0u8; length];
    reader.read_exact(&mut segment)?;
    return parse_textures(&segment, 0, header.virtual_bytes);
}

/// The textures of the dictionary that begins at `start` of a virtual segment. A model can
/// have one of its own.
pub(crate) fn parse_textures(segment: &[u8], start: usize, virtual_bytes: u64) -> Result<Vec<Texture>, CodecError>
{
    let truncated = || CodecError::new("truncated texture dictionary");
    let table = read_u32(segment, start.saturating_add(0x18))
        .and_then(|pointer| segment_offset(pointer, VIRTUAL_POINTER))
        .ok_or_else(truncated)?;
    let count = usize::from(read_u16(segment, start.saturating_add(0x1C)).ok_or_else(truncated)?);
    let pointers = segment
        .get(to_usize(table)?..)
        .and_then(|bytes| bytes.get(..count.saturating_mul(4)))
        .ok_or_else(truncated)?;
    let mut textures = Vec::with_capacity(count);
    for pointer in pointers.chunks_exact(4)
    {
        let record = read_u32(pointer, 0)
            .and_then(|pointer| segment_offset(pointer, VIRTUAL_POINTER))
            .and_then(|offset| usize::try_from(offset).ok())
            .and_then(|offset| segment.get(offset..))
            .ok_or_else(truncated)?;
        let code = read_u32(record, 0x20).ok_or_else(truncated)?;
        let Some(format) = PixelFormat::from_code(code) else
        {
            continue;
        };
        let texture =
            parse_texture(segment, record, format, virtual_bytes).ok_or_else(truncated)?;
        textures.push(texture);
    }
    return Ok(textures);
}

fn parse_texture(
    segment: &[u8],
    record: &[u8],
    format: PixelFormat,
    virtual_bytes: u64,
) -> Option<Texture>
{
    let name_offset = segment_offset(read_u32(record, 0x14)?, VIRTUAL_POINTER)?;
    let name = text_until_nul(segment.get(usize::try_from(name_offset).ok()?..)?);
    let data = segment_offset(read_u32(record, 0x48)?, PHYSICAL_POINTER)?;
    return Some(Texture {
        name: plain_name(&name),
        width: u32::from(read_u16(record, 0x1C)?),
        height: u32::from(read_u16(record, 0x1E)?),
        format,
        stride: u32::from(read_u16(record, 0x24)?),
        data_offset: virtual_bytes.checked_add(u64::from(data))?,
        levels: *record.get(0x27)?,
    });
}

pub(crate) fn plain_name(name: &str) -> String
{
    let lower = name.to_ascii_lowercase();
    let plain = lower.strip_prefix(NAME_PREFIX).unwrap_or(&lower);
    return plain.strip_suffix(NAME_SUFFIX).unwrap_or(plain).to_string();
}

/// The offset a resource pointer holds, when it points into `segment`.
fn segment_offset(pointer: u32, segment: u32) -> Option<u32>
{
    if pointer >> 28 != segment
    {
        return None;
    }
    return Some(pointer & 0x0FFF_FFFF);
}
