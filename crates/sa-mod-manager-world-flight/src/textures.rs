//! A texture as the graphics card takes it: packed as the game has it, with all of its smaller
//! sizes.

use sa_mod_manager_world_scene::{PackedTexture, PixelForm};

use crate::small_sizes::Pixels;

/// A block of packed pixels is so wide and high, and the smallest size has one.
const BLOCK: u32 = 4;
/// Pixels between these two are neither a hole nor solid.
const HALF_SEEN: std::ops::Range<u8> = 24..232;
/// A texture of which more than this share of what is there is half seen fades out softly, as
/// dirt and tyre marks do. Leaves and fences have only a rim of such pixels.
const SOFT: f32 = 0.4;
/// That can be told from a size with sides of so many pixels.
const ENOUGH_TO_TELL: u32 = 256;

/// What can be seen through a texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Clear
{
    Nowhere,
    /// It has holes.
    InHoles,
    /// It fades out.
    Softly,
}

/// Textures that can lie on the same page: of the same form and size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Kind
{
    pub(crate) form: Form,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// The same forms as [`PixelForm`], for a table to be sorted by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Form
{
    Dxt1,
    Dxt3,
    Dxt5,
    Bgra,
}

/// A texture with every size it can have, the largest first.
#[derive(Clone, Debug)]
pub(crate) struct Prepared
{
    pub(crate) kind: Kind,
    pub(crate) sizes: Vec<Vec<u8>>,
    pub(crate) clear: Clear,
}

impl Kind
{
    /// How many sizes there are, down to one block.
    pub(crate) fn sizes(self) -> u32
    {
        let least = self.width.min(self.height);
        return (least / BLOCK).max(1).ilog2().saturating_add(1);
    }

    pub(crate) fn side_of(self, size: u32) -> [u32; 2]
    {
        return [self.width, self.height].map(|side| return side.checked_shr(size).unwrap_or(0).max(1));
    }

    /// How many bytes all sizes of one take.
    pub(crate) fn weight(self) -> usize
    {
        let form = PixelForm::from(self.form);
        return (0..self.sizes()).map(|size| {
            let [width, height] = self.side_of(size);
            return form.bytes_of(width, height);
        }).sum();
    }

    /// The bytes of a row of blocks, or of a row of pixels.
    pub(crate) fn row_bytes(self, size: u32) -> u32
    {
        let [width, _] = self.side_of(size);
        return match self.form
        {
            Form::Dxt1 => width.div_ceil(BLOCK).saturating_mul(8),
            Form::Dxt3 | Form::Dxt5 => width.div_ceil(BLOCK).saturating_mul(16),
            Form::Bgra => width.saturating_mul(4),
        };
    }

    pub(crate) fn format(self) -> wgpu::TextureFormat
    {
        return match self.form
        {
            Form::Dxt1 => wgpu::TextureFormat::Bc1RgbaUnorm,
            Form::Dxt3 => wgpu::TextureFormat::Bc2RgbaUnorm,
            Form::Dxt5 => wgpu::TextureFormat::Bc3RgbaUnorm,
            Form::Bgra => wgpu::TextureFormat::Bgra8Unorm,
        };
    }
}

impl From<PixelForm> for Form
{
    fn from(form: PixelForm) -> Self
    {
        return match form
        {
            PixelForm::Dxt1 => Self::Dxt1,
            PixelForm::Dxt3 => Self::Dxt3,
            PixelForm::Dxt5 => Self::Dxt5,
            PixelForm::Bgra => Self::Bgra,
        };
    }
}

impl From<Form> for PixelForm
{
    fn from(form: Form) -> Self
    {
        return match form
        {
            Form::Dxt1 => Self::Dxt1,
            Form::Dxt3 => Self::Dxt3,
            Form::Dxt5 => Self::Dxt5,
            Form::Bgra => Self::Bgra,
        };
    }
}

impl Prepared
{
    /// `None` for one whose pixels are not all there.
    pub(crate) fn of(texture: PackedTexture) -> Option<Self>
    {
        let sides = [texture.width, texture.height];
        // The graphics card takes blocks only for sides that are made of whole ones.
        let clear = clear_in(&texture);
        let is_in_blocks = sides.iter().all(|side| return *side >= BLOCK && side.is_multiple_of(BLOCK));
        let form = if is_in_blocks { texture.form } else { PixelForm::Bgra };
        let kind = Kind { form: form.into(), width: texture.width.max(1), height: texture.height.max(1) };
        let mut sizes: Vec<Vec<u8>> = Vec::new();
        if form == texture.form
        {
            for (size, bytes) in (0..kind.sizes()).zip(texture.sizes)
            {
                let [width, height] = kind.side_of(size);
                let count = form.bytes_of(width, height);
                if bytes.len() < count
                {
                    break;
                }
                sizes.push(bytes.into_iter().take(count).collect());
            }
        }
        else
        {
            let picture = Pixels::unpacked(texture.form, texture.sizes.first()?, sides)?;
            sizes.push(picture.packed(form));
        }
        let last = u32::try_from(sizes.len().checked_sub(1)?).ok()?;
        if last.saturating_add(1) < kind.sizes()
        {
            let mut picture = Pixels::unpacked(form, sizes.last()?, kind.side_of(last))?;
            for _ in last.saturating_add(1)..kind.sizes()
            {
                picture = picture.halved();
                sizes.push(picture.packed(form));
            }
        }
        return Some(Self { kind, sizes, clear });
    }
}

fn clear_in(texture: &PackedTexture) -> Clear
{
    if !texture.is_open
    {
        return Clear::Nowhere;
    }
    // One bit for each pixel can only say that there is a hole. Otherwise one of the smaller
    // sizes says it as well as the largest one, where they are there.
    let side = |times: u32| return [texture.width, texture.height].map(|side| return side.checked_shr(times).unwrap_or(0).max(1));
    let enough = (0..).zip(&texture.sizes).find(|(times, _)| return side(*times).into_iter().all(|side| return side <= ENOUGH_TO_TELL)).or_else(|| return (0..).zip(&texture.sizes).last());
    let picture = enough.filter(|_| return texture.form != PixelForm::Dxt1).and_then(|(times, bytes)| return Pixels::unpacked(texture.form, bytes, side(times)));
    let Some(picture) = picture else
    {
        return Clear::InHoles;
    };
    let count = |is_so: fn(u8) -> bool| return picture.pixels.iter().filter(|[_, _, _, solid]| return is_so(*solid)).count();
    let (there, half) = (count(|solid| return solid >= HALF_SEEN.start), count(|solid| return HALF_SEEN.contains(&solid)));
    // cast: allow a texture has at most some million pixels
    return if half as f32 > there as f32 * SOFT { Clear::Softly } else { Clear::InHoles };
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn packed(form: PixelForm, width: u32, height: u32, sizes: u32) -> PackedTexture
    {
        let bytes = |size: u32| return vec![0; form.bytes_of(width >> size, height >> size)];
        return PackedTexture { name: "wall".to_string(), width, height, form, is_open: false, sizes: (0..sizes).map(bytes).collect() };
    }

    #[test]
    fn a_texture_gets_the_sizes_it_lacks_and_loses_none_it_has()
    {
        for (form, width, height, sizes) in [(PixelForm::Dxt1, 64, 32, 1), (PixelForm::Dxt5, 64, 32, 4), (PixelForm::Bgra, 32, 32, 2)]
        {
            let prepared = Prepared::of(packed(form, width, height, sizes)).expect("it is whole");
            assert_eq!(prepared.sizes.len(), 4, "down to one block");
            let total: usize = prepared.sizes.iter().map(Vec::len).sum();
            assert_eq!(total, prepared.kind.weight());
        }
    }

    #[test]
    fn dirt_fades_out_and_a_leaf_has_holes()
    {
        let clear = |solid: fn(usize) -> u8| {
            let bytes = (0..64).flat_map(|number| return [90, 90, 90, solid(number)]).collect();
            return clear_in(&PackedTexture { is_open: true, sizes: vec![bytes], ..packed(PixelForm::Bgra, 8, 8, 1) });
        };
        assert_eq!(clear(|number| return if number < 40 { 120 } else { 0 }), Clear::Softly);
        assert_eq!(clear(|number| return if number < 40 { 255 } else if number < 48 { 120 } else { 0 }), Clear::InHoles, "its rim is half seen");
        assert_eq!(clear_in(&packed(PixelForm::Bgra, 8, 8, 1)), Clear::Nowhere);
    }

    #[test]
    fn one_with_odd_sides_is_unpacked()
    {
        let prepared = Prepared::of(packed(PixelForm::Dxt1, 6, 6, 1)).expect("it is whole");
        assert_eq!((prepared.kind.form, prepared.sizes.len()), (Form::Bgra, 1));
        assert_eq!(prepared.sizes.first().map(Vec::len), Some(144));
    }

    #[test]
    fn one_that_is_torn_is_left_out_and_torn_small_sizes_are_made_anew()
    {
        assert!(Prepared::of(PackedTexture { sizes: vec![vec![0; 5]], ..packed(PixelForm::Dxt1, 8, 8, 1) }).is_none());
        let torn = PackedTexture { sizes: vec![vec![0; 32], vec![0; 3]], ..packed(PixelForm::Dxt1, 8, 8, 1) };
        assert_eq!(Prepared::of(torn).map(|prepared| return prepared.sizes.iter().map(Vec::len).collect::<Vec<_>>()), Some(vec![32, 8]));
    }
}
