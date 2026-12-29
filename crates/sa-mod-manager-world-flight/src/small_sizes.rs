//! The smaller sizes of a texture, half as wide and high each time. Seen from far away a
//! texture without them flickers, and many of a game come without. They are packed in the
//! same form as the texture, in blocks of four by four pixels.

use sa_mod_manager_volition_codecs::volition_texture::{decode_dxt1, decode_dxt3, decode_dxt5};
use sa_mod_manager_world_scene::PixelForm;

/// Red, green, blue and how solid it is.
type Pixel = [u8; 4];
type Block = [Pixel; 16];

/// A pixel that is less solid than this is a hole.
const HOLE: u8 = 128;

/// An unpacked picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pixels
{
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) pixels: Vec<Pixel>,
}

impl Pixels
{
    pub(crate) fn unpacked(form: PixelForm, bytes: &[u8], [width, height]: [u32; 2]) -> Option<Self>
    {
        let mut rgba = match form
        {
            PixelForm::Dxt1 => decode_dxt1(bytes, width, height).ok()?,
            PixelForm::Dxt3 => decode_dxt3(bytes, width, height).ok()?,
            PixelForm::Dxt5 => decode_dxt5(bytes, width, height).ok()?,
            PixelForm::Bgra => bytes.as_chunks::<4>().0.iter().flat_map(|[blue, green, red, solid]| return [*red, *green, *blue, *solid]).collect(),
        };
        let (width, height) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        rgba.truncate(width.checked_mul(height)?.checked_mul(4)?);
        let pixels = rgba.as_chunks::<4>().0.to_vec();
        return (pixels.len() == width.checked_mul(height)?).then_some(Self { width, height, pixels });
    }

    fn at(&self, column: usize, row: usize) -> Pixel
    {
        let (column, row) = (column.min(self.width.saturating_sub(1)), row.min(self.height.saturating_sub(1)));
        return self.pixels.get(row.saturating_mul(self.width).saturating_add(column)).copied().unwrap_or_default();
    }

    /// Half as wide and high. A hole gives its colour no weight, so nothing gets a dark rim.
    pub(crate) fn halved(&self) -> Self
    {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let mut pixels = Vec::with_capacity(width.saturating_mul(height));
        for row in 0..height
        {
            for column in 0..width
            {
                let (left, top) = (column.saturating_mul(2), row.saturating_mul(2));
                let (right, below) = (left.saturating_add(1), top.saturating_add(1));
                pixels.push(mean([self.at(left, top), self.at(right, top), self.at(left, below), self.at(right, below)]));
            }
        }
        return Self { width, height, pixels };
    }

    /// Pack it in this form.
    pub(crate) fn packed(&self, form: PixelForm) -> Vec<u8>
    {
        if form == PixelForm::Bgra
        {
            return self.pixels.iter().flat_map(|[red, green, blue, solid]| return [*blue, *green, *red, *solid]).collect();
        }
        let mut bytes = Vec::with_capacity(self.pixels.len());
        for top in (0..self.height).step_by(4)
        {
            for left in (0..self.width).step_by(4)
            {
                let mut block = Block::default();
                for (number, pixel) in block.iter_mut().enumerate()
                {
                    *pixel = self.at(left.saturating_add(number % 4), top.saturating_add(number / 4));
                }
                match form
                {
                    PixelForm::Dxt1 => {}
                    PixelForm::Dxt3 => bytes.extend(solid_in_steps(&block)),
                    PixelForm::Dxt5 | PixelForm::Bgra => bytes.extend(solid_between(&block)),
                }
                bytes.extend(colors(&block, form == PixelForm::Dxt1));
            }
        }
        return bytes;
    }
}

fn mean(four: [Pixel; 4]) -> Pixel
{
    let weight: u32 = four.iter().map(|pixel| return u32::from(pixel[3])).sum();
    let color = |channel: fn(&Pixel) -> u8| {
        let sum: u32 = four.iter().map(|pixel| return u32::from(channel(pixel)).saturating_mul(u32::from(pixel[3]))).sum();
        let plain: u32 = four.iter().map(|pixel| return u32::from(channel(pixel))).sum();
        return u8::try_from(sum.checked_div(weight).unwrap_or(plain / 4)).unwrap_or(u8::MAX);
    };
    return [color(|pixel| return pixel[0]), color(|pixel| return pixel[1]), color(|pixel| return pixel[2]), u8::try_from(weight / 4).unwrap_or(u8::MAX)];
}

fn brightness([red, green, blue, _]: Pixel) -> u32
{
    return u32::from(red).saturating_mul(3).saturating_add(u32::from(green).saturating_mul(6)).saturating_add(u32::from(blue));
}

/// Five, six and five bits.
fn short([red, green, blue, _]: Pixel) -> u16
{
    let part = |channel: u8, most: u16| return u16::from(channel).saturating_mul(most).saturating_add(127) / 255;
    return part(red, 31) << 11 | part(green, 63) << 5 | part(blue, 31);
}

fn long(short: u16) -> [i32; 3]
{
    let part = |bits: u16, most: i32| return i32::from(bits).saturating_mul(255).checked_div(most).unwrap_or(0);
    return [part(short >> 11, 31), part(short >> 5 & 63, 63), part(short & 31, 31)];
}

/// The colours of a block: the darkest and the brightest one, and for each pixel which of the
/// steps between them is nearest. With holes there is one step between them, and none.
fn colors(block: &Block, can_have_holes: bool) -> [u8; 8]
{
    let has_holes = can_have_holes && block.iter().any(|pixel| return pixel[3] < HOLE);
    let counted = || return block.iter().copied().filter(|pixel| return !has_holes || pixel[3] >= HOLE);
    let bright = short(counted().max_by_key(|pixel| return brightness(*pixel)).unwrap_or_default());
    let dark = short(counted().min_by_key(|pixel| return brightness(*pixel)).unwrap_or_default());
    // The order of the two says whether the block has holes.
    let (first, second) = if has_holes { (bright.min(dark), bright.max(dark)) } else { (bright.max(dark), bright.min(dark)) };
    let ([a, b, c], [x, y, z]) = (long(first), long(second));
    let between = |one: i32, two: i32, times: i32, parts: i32| return parts.saturating_sub(times).saturating_mul(one).saturating_add(times.saturating_mul(two)).checked_div(parts).unwrap_or(one);
    let step = |times: i32, parts: i32| return [between(a, x, times, parts), between(b, y, times, parts), between(c, z, times, parts)];
    let four = if has_holes { [[a, b, c], [x, y, z], step(1, 2), [a, b, c]] } else { [[a, b, c], [x, y, z], step(1, 3), step(2, 3)] };
    let steps = if has_holes { &four[..3] } else { &four[..] };
    let mut choices: u32 = 0;
    for (number, pixel) in (0_u32..).zip(block)
    {
        let choice = if has_holes && pixel[3] < HOLE { 3 } else { nearest(steps, *pixel) };
        choices |= choice << number.saturating_mul(2);
    }
    let ([p, q], [r, s], [t, u, v, w]) = (first.to_le_bytes(), second.to_le_bytes(), choices.to_le_bytes());
    // Two equal colours would say that there are holes.
    return if first == second && !has_holes { [p, q, r, s, 0, 0, 0, 0] } else { [p, q, r, s, t, u, v, w] };
}

fn nearest(steps: &[[i32; 3]], [red, green, blue, _]: Pixel) -> u32
{
    let apart = |step: &[i32; 3]| {
        let part = |one: i32, other: u8| {
            let apart = one.saturating_sub(i32::from(other));
            return apart.saturating_mul(apart);
        };
        let [x, y, z] = *step;
        return part(x, red).saturating_mul(3).saturating_add(part(y, green).saturating_mul(6)).saturating_add(part(z, blue));
    };
    return (0_u32..).zip(steps).min_by_key(|(_, step)| return apart(step)).map_or(0, |(number, _)| return number);
}

/// How solid each pixel is, in sixteen steps.
fn solid_in_steps(block: &Block) -> [u8; 8]
{
    let mut bits: u64 = 0;
    for (number, pixel) in (0_u32..).zip(block)
    {
        bits |= u64::from(u16::from(pixel[3]).saturating_add(8) / 17) << number.saturating_mul(4);
    }
    return bits.to_le_bytes();
}

/// How solid each pixel is, in eight steps between the least and the most solid one.
fn solid_between(block: &Block) -> [u8; 8]
{
    let most = block.iter().map(|pixel| return pixel[3]).max().unwrap_or_default();
    let least = block.iter().map(|pixel| return pixel[3]).min().unwrap_or_default();
    let mut bits: u64 = u64::from(most) | u64::from(least) << 8;
    if most > least
    {
        let whole = u32::from(most.saturating_sub(least));
        for (number, pixel) in (0_u32..).zip(block)
        {
            // 0 is the most solid one, 1 the least, and 2 to 7 go down from the first.
            let down = u32::from(most.saturating_sub(pixel[3])).saturating_mul(7).saturating_add(whole / 2).checked_div(whole).unwrap_or(0);
            let choice = match down { 0 => 0, 7.. => 1, between => between.saturating_add(1) };
            bits |= u64::from(choice) << number.saturating_mul(3).saturating_add(16);
        }
    }
    return bits.to_le_bytes();
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests
{
    use super::*;

    /// A slope of grey from the left to the right, solid in its upper half.
    fn slope(has_holes: bool) -> Pixels
    {
        let pixel = |number: usize| {
            let grey = u8::try_from(number % 16 * 16).expect("a brightness");
            return [grey, grey, grey, if has_holes && number / 16 >= 8 { 0 } else { 255 }];
        };
        return Pixels { width: 16, height: 16, pixels: (0..256).map(pixel).collect() };
    }

    #[test]
    fn what_is_packed_looks_the_same_when_it_is_unpacked()
    {
        for (form, has_holes) in [(PixelForm::Dxt1, false), (PixelForm::Dxt1, true), (PixelForm::Dxt3, true), (PixelForm::Dxt5, true), (PixelForm::Bgra, true)]
        {
            let picture = slope(has_holes);
            let bytes = picture.packed(form);
            assert_eq!(bytes.len(), form.bytes_of(16, 16));
            let again = Pixels::unpacked(form, &bytes, [16, 16]).expect("it can be read");
            for (one, other) in picture.pixels.iter().zip(&again.pixels)
            {
                assert_eq!(one[3], other[3], "{form:?}");
                assert!(one[3] == 0 || one[0].abs_diff(other[0]) <= 9, "{form:?}: {one:?} {other:?}");
            }
        }
    }

    #[test]
    fn a_block_of_one_colour_keeps_it()
    {
        let plain = Pixels { width: 4, height: 4, pixels: vec![[255, 0, 0, 255]; 16] };
        let again = Pixels::unpacked(PixelForm::Dxt1, &plain.packed(PixelForm::Dxt1), [4, 4]).expect("it can be read");
        assert_eq!(again, plain);
    }

    #[test]
    fn half_as_large_a_hole_leaves_no_dark_rim()
    {
        let leaf = Pixels { width: 2, height: 2, pixels: vec![[0, 200, 0, 255], [0, 0, 0, 0], [0, 200, 0, 255], [0, 0, 0, 0]] };
        assert_eq!(leaf.halved().pixels, [[0, 200, 0, 127]]);
        let clear = Pixels { width: 1, height: 1, pixels: vec![[8, 8, 8, 0]] };
        assert_eq!(clear.halved().pixels, [[8, 8, 8, 0]]);
    }
}
