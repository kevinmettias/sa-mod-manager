//! A pair of `.peg_pc` files with more than one texture: the header lists them
//! and the other file has their pixels.

use sa_mod_manager_world_scene::{PackedTexture as SceneTexture, PixelForm};

use crate::MapImage;
use crate::prelude::{AppError, read_u16, read_u32};
use crate::volition_texture::PixelFormat;

const MAGIC: &[u8] = b"GEKV";
const VERSION: u32 = 10;
const COUNT_AT: usize = 0x10;
const FIRST_RECORD_AT: usize = 0x18;
const RECORD_BYTES: usize = 0x30;
/// Where in a record the number of its bytes is.
const BYTES_AT: usize = 28;

/// One texture of a pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PackedTexture<'pack>
{
    /// Its name in the game, without the ending of the file it was made from.
    pub(super) name: &'pack str,
    width: u16,
    height: u16,
    format: u16,
    /// How many bytes it has in all its sizes, the largest first and each next one half
    /// as wide and high.
    bytes: usize,
    /// From its first pixel to the end of the pack.
    pixels: &'pack [u8],
}

/// Whether one can see through a texture somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Holes
{
    Some,
    None,
    /// If its format says how solid each pixel is.
    AsItsFormat,
}

/// Blocks of four by four pixels are no smaller than this.
const LEAST_SIDE: u16 = 4;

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

    /// The texture as it is packed, called `name`, in its sizes from the first that is no
    /// longer than `longest` along a side. One that has only a larger size comes in that.
    /// `None` for one in an unknown format or without its pixels.
    pub(super) fn in_sizes(&self, name: &str, longest: u16, holes: Holes) -> Option<SceneTexture>
    {
        let form = match PixelFormat::from_number(self.format)?
        {
            PixelFormat::Dxt1 => PixelForm::Dxt1,
            PixelFormat::Dxt3 => PixelForm::Dxt3,
            PixelFormat::Dxt5 => PixelForm::Dxt5,
            PixelFormat::Plain => PixelForm::Bgra,
        };
        let mut sizes: Vec<([u16; 2], &[u8])> = Vec::new();
        let mut rest = self.pixels.get(..self.bytes)?;
        let [mut width, mut height] = [self.width.max(1), self.height.max(1)];
        while let Some((own, others)) = rest.split_at_checked(form.bytes_of(u32::from(width), u32::from(height)))
        {
            if sizes.last().is_some_and(|([wide, high], _)| return wide.max(high) > &longest)
            {
                sizes.clear();
            }
            sizes.push(([width, height], own));
            if width.max(height) <= LEAST_SIDE
            {
                break;
            }
            rest = others;
            (width, height) = ((width / 2).max(1), (height / 2).max(1));
        }
        let [width, height] = sizes.first()?.0.map(u32::from);
        let sizes = sizes.into_iter().map(|(_, own)| return own.to_vec()).collect();
        let is_open = match holes
        {
            Holes::Some => true,
            Holes::None => false,
            Holes::AsItsFormat => form != PixelForm::Dxt1,
        };
        return Some(SceneTexture { name: name.to_string(), width, height, form, is_open, sizes });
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
                bytes: usize::try_from(read_u32(record, BYTES_AT)?).ok()?,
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
            header.extend_from_slice(&[0; BYTES_AT - 10]);
            header.extend_from_slice(&u32::try_from(own.len()).expect("small").to_le_bytes());
            header.extend_from_slice(&[0; RECORD_BYTES - BYTES_AT - 4]);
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
    fn a_texture_comes_in_the_sizes_that_are_wanted()
    {
        let own = [vec![1; 128], vec![2; 32], vec![3; 8]].concat();
        let (header, pixels) = pack(&[("Wall", [16, 16], 400, &own), ("Leaf", [16, 16], 402, &[9; 256]), ("odd", [4, 4], 999, &[0; 8])]);
        let textures = packed_textures(&header, &pixels).expect("a pack");
        let sizes = |at: usize, longest: u16| {
            let texture = textures.get(at).expect("three").in_sizes("it", longest, Holes::AsItsFormat)?;
            return Some((texture.width, texture.sizes.iter().map(|size| return (size.len(), size.first().copied())).collect::<Vec<_>>()));
        };
        assert_eq!(sizes(0, 256), Some((16, vec![(128, Some(1)), (32, Some(2)), (8, Some(3))])));
        assert_eq!(sizes(0, 8), Some((8, vec![(32, Some(2)), (8, Some(3))])));
        assert_eq!(sizes(1, 8), Some((16, vec![(256, Some(9))])), "it has no smaller size");
        assert_eq!(sizes(2, 256), None, "nobody knows that format");
        let is_open = |at: usize, holes: Holes| return textures.get(at).and_then(|texture| return texture.in_sizes("it", 256, holes)).map(|texture| return texture.is_open);
        assert_eq!([Holes::Some, Holes::None, Holes::AsItsFormat].map(|holes| return is_open(0, holes)), [Some(true), Some(false), Some(false)]);
        assert_eq!([Holes::Some, Holes::None, Holes::AsItsFormat].map(|holes| return is_open(1, holes)), [Some(true), Some(false), Some(true)]);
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
