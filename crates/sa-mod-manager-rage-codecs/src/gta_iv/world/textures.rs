//! The textures of a file (`.wtd`), or those that a model brings with it, packed as they are.

use sa_mod_manager_world_scene::{PackedTexture, PixelForm};

use super::FilePlace;
use super::resource_data::ResourceData;
use crate::texture_dictionary::{Texture, parse_textures};
use crate::texture_pixels::PixelFormat;
use crate::{CodecError, FileSource};

/// A texture is handed over no larger than this along a side: closer than that the view from
/// above does not come.
const LONGEST_SIDE: u32 = 256;

/// The textures of a file.
pub(super) fn of_file<S: FileSource>(source: &S, place: &FilePlace) -> Result<Vec<PackedTexture>, CodecError>
{
    return Ok(of_list(&ResourceData::read(source, place)?, 0));
}

/// The textures of the list that begins at `start` of a file.
pub(super) fn of_list(data: &ResourceData, start: usize) -> Vec<PackedTexture>
{
    let first_part = data.bytes.get(..data.second).unwrap_or_default();
    let second = u64::try_from(data.second).unwrap_or(u64::MAX);
    // error: allow a list that cannot be read has no textures
    let textures = parse_textures(first_part, start, second).unwrap_or_default();
    let packed = textures.iter().filter_map(|texture| {
        let sizes = Sizes::of(texture)?;
        let mut at = usize::try_from(texture.data_offset.checked_add(sizes.skipped)?).ok()?;
        let mut bytes = Vec::with_capacity(sizes.lengths.len());
        for length in &sizes.lengths
        {
            let end = at.checked_add(*length)?;
            let Some(size) = data.bytes.get(at..end) else
            {
                break;
            };
            bytes.push(size.to_vec());
            at = end;
        }
        return sizes.packed(texture, bytes);
    });
    return packed.collect();
}

/// The sizes of a texture that are handed over.
struct Sizes
{
    form: PixelForm,
    width: u32,
    height: u32,
    /// How many bytes larger sizes take in front of these.
    skipped: u64,
    lengths: Vec<usize>,
}

impl Sizes
{
    fn of(texture: &Texture) -> Option<Self>
    {
        let form = match texture.format
        {
            PixelFormat::Dxt1 => PixelForm::Dxt1,
            PixelFormat::Dxt3 => PixelForm::Dxt3,
            PixelFormat::Dxt5 => PixelForm::Dxt5,
            PixelFormat::A8R8G8B8 => PixelForm::Bgra,
        };
        let side = |side: u32, halvings: u32| return side.checked_shr(halvings).unwrap_or(0).max(1);
        let longest = texture.width.max(texture.height);
        let mut skipped = 0_u64;
        let mut first = 0_u32;
        let last = u32::from(texture.levels.max(1)).saturating_sub(1);
        while first < last && side(longest, first) > LONGEST_SIDE
        {
            let bytes = form.bytes_of(side(texture.width, first), side(texture.height, first));
            skipped = skipped.checked_add(u64::try_from(bytes).ok()?)?;
            first = first.saturating_add(1);
        }
        let lengths = (first..=last).map(|halvings| return form.bytes_of(side(texture.width, halvings), side(texture.height, halvings))).collect();
        let is_there = texture.width > 0 && texture.height > 0;
        return is_there.then(|| return Self { form, width: side(texture.width, first), height: side(texture.height, first), skipped, lengths });
    }

    /// `None` when not even the first of the sizes is there.
    fn packed(&self, texture: &Texture, sizes: Vec<Vec<u8>>) -> Option<PackedTexture>
    {
        // Whether something is seen through it is up to the surface it is on.
        return (!sizes.is_empty()).then(|| return PackedTexture { name: texture.name.clone(), width: self.width, height: self.height, form: self.form, is_open: true, sizes });
    }
}
