//! A texture that is unpacked in the sizes that are needed, when they are needed.

use std::sync::{Arc, OnceLock};

use sa_mod_manager_volition_codecs::volition_texture::{decode_dxt1, decode_dxt3, decode_dxt5};
use sa_mod_manager_world_scene::{PackedTexture, PixelForm};

/// The pixels of one size: red, green, blue and how solid each is. The colours are
/// already dimmed by that, so what cannot be seen adds nothing where pixels are mixed.
#[derive(Debug, Default)]
pub(crate) struct Pixels
{
    width: usize,
    height: usize,
    pixels: Vec<[u8; 4]>,
}

/// A texture on a shape.
#[derive(Debug)]
pub struct Skin
{
    packed: Arc<PackedTexture>,
    is_open: bool,
    sizes: Vec<OnceLock<Pixels>>,
    /// The same texture for surfaces that nothing is seen through.
    solid: OnceLock<Arc<Self>>,
}

impl Skin
{
    #[must_use]
    pub fn new(mut packed: PackedTexture) -> Self
    {
        // A size without pixels says that there are no further ones.
        let there = packed.sizes.iter().take_while(|size| return !size.is_empty()).count();
        packed.sizes.truncate(there);
        let is_open = packed.is_open;
        return Self::of(Arc::new(packed), is_open);
    }

    fn of(packed: Arc<PackedTexture>, is_open: bool) -> Self
    {
        let halvings = packed.width.max(packed.height).max(1).ilog2();
        let sizes = (0..=halvings).map(|_| return OnceLock::new()).collect();
        return Self { packed, is_open, sizes, solid: OnceLock::new() };
    }

    /// The texture without its holes. What its pixels say about them can mean something else
    /// on a wall, as how much it shines.
    #[must_use]
    pub fn without_holes(self: &Arc<Self>) -> Arc<Self>
    {
        if !self.is_open
        {
            return Arc::clone(self);
        }
        return Arc::clone(self.solid.get_or_init(|| return Arc::new(Self::of(Arc::clone(&self.packed), false))));
    }

    /// Whether some of it can be seen through.
    #[must_use]
    pub fn is_open(&self) -> bool
    {
        return self.is_open;
    }

    /// How many bytes it takes, packed and in the sizes that were unpacked.
    #[must_use]
    pub fn weight(&self) -> usize
    {
        let packed: usize = self.packed.sizes.iter().map(Vec::len).sum();
        let open = self.sizes.iter().filter_map(OnceLock::get).map(|size| return size.pixels.len().saturating_mul(4));
        return open.fold(packed, usize::saturating_add);
    }

    /// The pixels in its own size.
    pub(crate) fn pixel_count(&self) -> f32
    {
        // cast: allow the sides of a texture are far below what an f32 holds exactly
        return self.packed.width as f32 * self.packed.height as f32;
    }

    /// The size in which one point of a picture covers about one pixel, where it covers
    /// `pixels` of the texture's own.
    pub(crate) fn for_cover(&self, pixels: f32) -> &Pixels
    {
        let halvings = pixels.max(1.0).log2() / 2.0;
        // cast: allow a texture is halved some ten times at most
        let wanted = (halvings + 0.25) as usize;
        return self.size(wanted.min(self.sizes.len().saturating_sub(1)));
    }

    fn size(&self, halvings: usize) -> &Pixels
    {
        const NOTHING: &Pixels = &Pixels { width: 0, height: 0, pixels: Vec::new() };
        let Some(size) = self.sizes.get(halvings) else
        {
            return NOTHING;
        };
        return size.get_or_init(|| {
            return match (self.unpacked(halvings), halvings.checked_sub(1))
            {
                (Some(pixels), _) => pixels,
                (None, Some(larger)) => self.size(larger).halved(),
                (None, None) => Pixels::default(),
            };
        });
    }

    /// One of the sizes that come packed.
    fn unpacked(&self, halvings: usize) -> Option<Pixels>
    {
        let bytes = self.packed.sizes.get(halvings)?;
        let times = u32::try_from(halvings).ok()?;
        let [width, height] = [self.packed.width, self.packed.height].map(|side| return side.checked_shr(times).unwrap_or(0).max(1));
        let mut rgba = match self.packed.form
        {
            PixelForm::Dxt1 => decode_dxt1(bytes, width, height).ok()?,
            PixelForm::Dxt3 => decode_dxt3(bytes, width, height).ok()?,
            PixelForm::Dxt5 => decode_dxt5(bytes, width, height).ok()?,
            PixelForm::Bgra => with_red_first(bytes),
        };
        let (width, height) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        rgba.truncate(width.checked_mul(height)?.checked_mul(4)?);
        let is_open = self.is_open;
        let pixels: Vec<[u8; 4]> = rgba.as_chunks::<4>().0.iter().map(|pixel| return if is_open { dimmed(*pixel) } else { solid(*pixel) }).collect();
        return (pixels.len() == width.checked_mul(height)?).then_some(Pixels { width, height, pixels });
    }
}

fn with_red_first(bytes: &[u8]) -> Vec<u8>
{
    return bytes.as_chunks::<4>().0.iter().flat_map(|[blue, green, red, solid]| return [*red, *green, *blue, *solid]).collect();
}

fn solid([red, green, blue, _]: [u8; 4]) -> [u8; 4]
{
    return [red, green, blue, u8::MAX];
}

/// The colours dimmed by how solid the pixel is.
fn dimmed([red, green, blue, solid]: [u8; 4]) -> [u8; 4]
{
    let part = |channel: u8| return u8::try_from(u16::from(channel).saturating_mul(u16::from(solid)).saturating_add(127) / 255).unwrap_or(u8::MAX);
    return [part(red), part(green), part(blue), solid];
}

impl Pixels
{
    /// Half as wide and high, each pixel the mean of the four it stands for.
    fn halved(&self) -> Self
    {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let mut pixels = Vec::with_capacity(width.saturating_mul(height));
        for row in 0..height
        {
            for column in 0..width
            {
                let (left, top) = (column.saturating_mul(2), row.saturating_mul(2));
                let four = [(left, top), (left.saturating_add(1), top), (left, top.saturating_add(1)), (left.saturating_add(1), top.saturating_add(1))];
                let mut sums = [2_u16; 4];
                for (x, y) in four
                {
                    let pixel = self.pixel(x.min(self.width.saturating_sub(1)), y.min(self.height.saturating_sub(1)));
                    for (sum, channel) in sums.iter_mut().zip(pixel)
                    {
                        *sum = sum.saturating_add(u16::from(channel));
                    }
                }
                pixels.push(sums.map(|sum| return u8::try_from(sum / 4).unwrap_or(u8::MAX)));
            }
        }
        return Self { width, height, pixels };
    }

    fn pixel(&self, column: usize, row: usize) -> [u8; 4]
    {
        return self.pixels.get(row.saturating_mul(self.width).saturating_add(column)).copied().unwrap_or([0; 4]);
    }

    /// The colour at a place of the texture, which repeats in both directions, mixed from
    /// the four pixels around it. Each channel goes from 0 to 255.
    pub(crate) fn at(&self, across: f32, down: f32) -> [f32; 4]
    {
        let (left, right, x) = beside(across, self.width);
        let (above, below, y) = beside(down, self.height);
        let upper = [self.pixel(left, above), self.pixel(right, above)];
        let lower = [self.pixel(left, below), self.pixel(right, below)];
        let mixed = |[one, other]: [[u8; 4]; 2]| {
            let [a, b, c, d] = one.map(f32::from);
            let [e, f, g, h] = other.map(f32::from);
            return [a + (e - a) * x, b + (f - b) * x, c + (g - c) * x, d + (h - d) * x];
        };
        let ([a, b, c, d], [e, f, g, h]) = (mixed(upper), mixed(lower));
        return [a + (e - a) * y, b + (f - b) * y, c + (g - c) * y, d + (h - d) * y];
    }
}

/// The two pixels a place lies between, and how far it is on the way to the second.
fn beside(place: f32, count: usize) -> (usize, usize, f32)
{
    let at = (place - place.floor()) * super::area::counted(count) - 0.5;
    let before = at.floor();
    let last = count.saturating_sub(1);
    // cast: allow it lies between -1 and the count, and what is below zero is the last one
    let first = if before < 0.0 { last } else { (before as usize).min(last) };
    let second = if first >= last { 0 } else { first.saturating_add(1) };
    return (first, second, at - before);
}
