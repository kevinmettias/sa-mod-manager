//! A pair of `.peg_pc` files with more than one texture: the header lists them
//! and the other file has their pixels.

use crate::MapImage;
use crate::prelude::{AppError, read_u16, read_u32};
use crate::volition_texture::PixelFormat;

const MAGIC: &[u8] = b"GEKV";
const VERSION: u32 = 10;
const COUNT_AT: usize = 0x10;
const FIRST_RECORD_AT: usize = 0x18;
const RECORD_BYTES: usize = 0x30;

/// One texture of a pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PackedTexture<'pack>
{
    /// Its name in the game, without the ending of the file it was made from.
    pub(super) name: &'pack str,
    width: u16,
    height: u16,
    format: u16,
    /// From its first pixel to the end of the pack.
    pixels: &'pack [u8],
}

impl PackedTexture<'_>
{
    pub(super) fn picture(&self) -> Result<MapImage, AppError>
    {
        let format = PixelFormat::from_number(self.format).ok_or_else(|| {
            return AppError::Usage(format!("texture `{}` has the unknown pixel format {}", self.name, self.format));
        })?;
        let (width, height) = (u32::from(self.width), u32::from(self.height));
        let rgba = format.decode(self.pixels, width, height)?;
        return Ok(MapImage { width, height, rgba });
    }
}

/// The textures of a pack, in its order. `None` when `header` is not the header
/// of a pack or one of its textures lies outside of `pixels`.
pub(super) fn packed_textures<'pack>(header: &'pack [u8], pixels: &'pack [u8]) -> Option<Vec<PackedTexture<'pack>>>
{
    if header.get(..MAGIC.len())? != MAGIC || read_u32(header, MAGIC.len())? != VERSION
    {
        return None;
    }
    let count = usize::from(read_u16(header, COUNT_AT)?);
    let names_at = count.checked_mul(RECORD_BYTES)?.checked_add(FIRST_RECORD_AT)?;
    let records = header.get(FIRST_RECORD_AT..names_at)?.as_chunks::<RECORD_BYTES>().0;
    // The names follow the records, each with a zero after it.
    let mut names = header.get(names_at..)?.split(|byte| return *byte == 0);
    return records
        .iter()
        .map(|record| {
            let name = std::str::from_utf8(names.next()?).ok()?;
            return Some(PackedTexture {
                name: name.rsplit_once('.').map_or(name, |(stem, _)| return stem),
                width: read_u16(record, 4)?,
                height: read_u16(record, 6)?,
                format: read_u16(record, 8)?,
                pixels: pixels.get(usize::try_from(read_u32(record, 0)?).ok()?..)?,
            });
        })
        .collect();
}

#[cfg(test)]
pub(super) mod tests
{
    use super::*;

    /// A pack of textures: name, sides, number of the format, and pixels.
    pub(crate) fn pack(textures: &[(&str, [u16; 2], u16, &[u8])]) -> (Vec<u8>, Vec<u8>)
    {
        let count = u16::try_from(textures.len()).expect("few");
        let mut header = [MAGIC, &VERSION.to_le_bytes(), &[0; 8], &count.to_le_bytes(), &[0; 6]].concat();
        let mut pixels = Vec::new();
        for (_, [width, height], format, own) in textures
        {
            header.extend_from_slice(&u32::try_from(pixels.len()).expect("small").to_le_bytes());
            header.extend([width, height, format].iter().flat_map(|field| return field.to_le_bytes()));
            header.extend_from_slice(&[0; RECORD_BYTES - 10]);
            pixels.extend_from_slice(own);
        }
        for (name, ..) in textures
        {
            header.extend_from_slice(format!("{name}.tga\0").as_bytes());
        }
        return (header, pixels);
    }

    #[test]
    fn each_texture_has_its_name_and_its_own_pixels()
    {
        // Blue and half transparent, then red.
        let (header, pixels) = pack(&[("Low", [1, 1], 407, &[255, 0, 0, 128]), ("high", [1, 1], 407, &[0, 0, 255, 255])]);
        let textures = packed_textures(&header, &pixels).expect("a pack");
        assert_eq!(textures.iter().map(|texture| return texture.name).collect::<Vec<_>>(), ["Low", "high"]);
        let pictures: Vec<_> = textures.iter().map(|texture| return texture.picture().expect("read").rgba).collect();
        assert_eq!(pictures, [[0, 0, 255, 128], [255, 0, 0, 255]]);
    }

    #[test]
    fn a_pack_that_is_cut_off_or_no_pack_is_refused()
    {
        let (header, pixels) = pack(&[("a", [1, 1], 407, &[0; 4]), ("b", [1, 1], 407, &[0; 4])]);
        let start = |bytes: &[u8], length: usize| return bytes.get(..length).expect("longer than that").to_vec();
        assert_eq!(packed_textures(&header, &start(&pixels, 3)), None);
        assert_eq!(packed_textures(&start(&header, 0x40), &pixels), None);
        assert_eq!(packed_textures(b"PEGV", &pixels), None);
        let without_last = start(&pixels, 7);
        let cut = packed_textures(&header, &without_last).expect("a pack");
        assert!(cut.last().expect("two").picture().is_err());
        let (header, pixels) = pack(&[("a", [1, 1], 999, &[0; 4])]);
        let error = packed_textures(&header, &pixels).expect("a pack").first().expect("one").picture().expect_err("refused").to_string();
        assert!(error.contains("`a`") && error.contains("999"), "{error}");
    }
}
