//! BC7 blocks in mode 6: one subset, four channels with seven bits and a shared low bit at
//! each end of a line through the block's colours, and four bits for each pixel along it.
//! It is the mode for colour and alpha that stays close to the picture, which is what a map
//! tile is.

#![allow(clippy::arithmetic_side_effects)]

/// One pixel as the bytes of its colour: red, green, blue and alpha.
pub(super) type Rgba = [u8; 4];

/// How far along the line the four-bit index of a pixel takes it, of 64.
const WEIGHTS: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

/// The same, from zero to one, so a pixel's place is compared without dividing again.
const PLACES: [f32; 16] = [0.0, 0.0625, 0.140625, 0.203125, 0.265625, 0.328125, 0.40625, 0.46875, 0.53125, 0.59375, 0.671875, 0.734375, 0.796875, 0.859375, 0.9375, 1.0];

/// The bits of one block, written from the first byte's lowest bit on.
struct Writing
{
    bits: u128,
    at: u32,
}

impl Writing
{
    fn put(&mut self, value: u32, count: u32)
    {
        let mask = if count >= 32 { u32::MAX } else { (1_u32 << count).wrapping_sub(1) };
        let bits = u128::from(value & mask);
        self.bits |= bits.checked_shl(self.at).unwrap_or(0);
        self.at = self.at.saturating_add(count);
    }

    fn done(self) -> [u8; 16]
    {
        return self.bits.to_le_bytes();
    }
}

/// Reads a block the way the graphics card does.
#[cfg(test)]
struct Reading
{
    bits: u128,
    at: u32,
}

#[cfg(test)]
impl Reading
{
    fn take(&mut self, count: u32) -> u32
    {
        let mask = if count >= 32 { u32::MAX } else { (1_u32 << count).wrapping_sub(1) };
        let value = (self.bits >> self.at) & u128::from(mask);
        self.at = self.at.saturating_add(count);
        // cast: allow the mask holds at most 32 bits
        return value as u32;
    }
}

#[cfg(test)]
fn interpolate(low: Rgba, high: Rgba, weight: u32) -> Rgba
{
    let mix = |a: u8, b: u8| -> u8 {
        // cast: allow both ends and the weight are small
        let value = ((64 - weight) * u32::from(a) + weight * u32::from(b) + 32) >> 6;
        // cast: allow the value lies between 0 and 255
        return value as u8;
    };
    let [lr, lg, lb, la] = low;
    let [hr, hg, hb, ha] = high;
    return [mix(lr, hr), mix(lg, hg), mix(lb, hb), mix(la, ha)];
}

/// The seven bits of each channel of both ends, and the low bit they share.
struct Ends
{
    first_high: [u8; 4],
    second_high: [u8; 4],
    low: u8,
    first: Rgba,
    second: Rgba,
}

/// The closest colours to the two ends that can share one low bit.
fn quantize_ends(low: [f32; 4], high: [f32; 4]) -> Ends
{
    let channel = |value: f32, low_bit: u8| -> (u8, u8) {
        let low = f32::from(low_bit);
        // cast: allow a colour lies between 0 and 255
        let high = ((value - low) / 2.0).round().clamp(0.0, 127.0) as u8;
        return (high, high.saturating_mul(2).saturating_add(low_bit));
    };
    let mut best: Option<Ends> = None;
    let mut best_error = f32::INFINITY;
    for low_bit in 0..=1_u8
    {
        let mut first_high = [0_u8; 4];
        let mut second_high = [0_u8; 4];
        let mut first = [0_u8; 4];
        let mut second = [0_u8; 4];
        let mut error = 0.0_f32;
        for (index, (one, other)) in low.iter().zip(high.iter()).enumerate()
        {
            let (oh, ov) = channel(*one, low_bit);
            let (th, tv) = channel(*other, low_bit);
            error += (one - f32::from(ov)).powi(2) + (other - f32::from(tv)).powi(2);
            if let Some(slot) = first_high.get_mut(index)
            {
                *slot = oh;
            }
            if let Some(slot) = second_high.get_mut(index)
            {
                *slot = th;
            }
            if let Some(slot) = first.get_mut(index)
            {
                *slot = ov;
            }
            if let Some(slot) = second.get_mut(index)
            {
                *slot = tv;
            }
        }
        if error < best_error
        {
            best_error = error;
            best = Some(Ends { first_high, second_high, low: low_bit, first, second });
        }
    }
    return best.unwrap_or(Ends { first_high: [0; 4], second_high: [0; 4], low: 0, first: [0; 4], second: [0; 4] });
}

/// The place whose weight is nearest a point on the line, from zero to fifteen. The
/// weights are the rounded sixteenths of sixty-four, so only the three nearest a
/// sixteenth have to be tried.
fn nearest_place(along: f32) -> u8
{
    // cast: allow the point lies between zero and one, so the scaled one too
    let near = (along * 15.0).floor().clamp(0.0, 15.0) as usize;
    let mut best = (f32::INFINITY, 0_u8);
    for index in near.saturating_sub(1)..=(near.saturating_add(1)).min(15)
    {
        let at = PLACES.get(index).copied().unwrap_or(0.0);
        let error = (along - at) * (along - at);
        if error < best.0
        {
            best = (error, u8::try_from(index).unwrap_or(0));
        }
    }
    return best.1;
}

/// Where every pixel lies along the line between the two continuous colours.
fn nearest_indices(pixels: &[Rgba; 16], low: [f32; 4], high: [f32; 4]) -> [u8; 16]
{
    let mut direction = [0.0_f32; 4];
    let mut length = 0.0_f32;
    for (slot, (lo, hi)) in direction.iter_mut().zip(low.iter().zip(high.iter()))
    {
        let step = *hi - *lo;
        *slot = step;
        length += step * step;
    }
    let mut indices = [0_u8; 16];
    if length < 1.0e-6
    {
        return indices;
    }
    let scale = 1.0 / length;
    for (slot, pixel) in indices.iter_mut().zip(pixels.iter())
    {
        let mut along = 0.0_f32;
        for ((value, wanted), step) in pixel.iter().zip(low.iter()).zip(direction.iter())
        {
            along += (f32::from(*value) - *wanted) * *step;
        }
        *slot = nearest_place((along * scale).clamp(0.0, 1.0));
    }
    return indices;
}

/// The ends of the line that fit these pixels and their places on it best; `current` stays
/// when the places lie too close together to tell a line from them.
fn least_squares(pixels: &[Rgba; 16], indices: &[u8; 16], current: ([f32; 4], [f32; 4])) -> ([f32; 4], [f32; 4])
{
    let (mut a, mut b, mut d) = (0.0_f32, 0.0_f32, 0.0_f32);
    let mut sum_low = [0.0_f32; 4];
    let mut sum_high = [0.0_f32; 4];
    for (pixel, index) in pixels.iter().zip(indices.iter())
    {
        let t = PLACES.get(usize::from(*index)).copied().unwrap_or(0.0);
        let (here, there) = (1.0 - t, t);
        a += here * here;
        b += here * there;
        d += there * there;
        for ((value, low), high) in pixel.iter().zip(sum_low.iter_mut()).zip(sum_high.iter_mut())
        {
            let value = f32::from(*value);
            *low += here * value;
            *high += there * value;
        }
    }
    let determinant = a * d - b * b;
    if determinant.abs() < 1.0e-6
    {
        return current;
    }
    let mut low = [0.0_f32; 4];
    let mut high = [0.0_f32; 4];
    for (((slot_low, slot_high), y0), y1) in low.iter_mut().zip(high.iter_mut()).zip(sum_low.iter()).zip(sum_high.iter())
    {
        let wanted_low = (*y0 * d - *y1 * b) / determinant;
        let wanted_high = (a * *y1 - b * *y0) / determinant;
        *slot_low = wanted_low.clamp(0.0, 255.0);
        *slot_high = wanted_high.clamp(0.0, 255.0);
    }
    return (low, high);
}

/// Where every pixel lies along the line between two colours the card builds. The nearest
/// place along the line is the nearest shade too, so the line is all it takes.
fn integer_indices(pixels: &[Rgba; 16], low: Rgba, high: Rgba) -> [u8; 16]
{
    let as_float = |pixel: Rgba| -> [f32; 4] {
        let [r, g, b, a] = pixel;
        return [f32::from(r), f32::from(g), f32::from(b), f32::from(a)];
    };
    return nearest_indices(pixels, as_float(low), as_float(high));
}

/// One BC7 block of 16 pixels in mode 6.
pub(super) fn encode_block(pixels: &[Rgba; 16]) -> [u8; 16]
{
    return encode_block_passes(pixels, 3);
}

/// One BC7 block in mode 6, fitting the line to the pixels this many times.
pub(super) fn encode_block_passes(pixels: &[Rgba; 16], passes: u8) -> [u8; 16]
{
    // Begin at the two colours farthest apart in brightness, then fit the line to the block.
    let brightness = |pixel: &Rgba| -> f32 {
        let [r, g, b, a] = *pixel;
        // cast: allow a channel lies between 0 and 255
        return 0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b) + 0.02 * f32::from(a);
    };
    let (mut darkest, mut lightest) = (0_usize, 0_usize);
    let (mut dark_value, mut light_value) = (f32::INFINITY, f32::NEG_INFINITY);
    for (index, pixel) in pixels.iter().enumerate()
    {
        let value = brightness(pixel);
        if value < dark_value
        {
            dark_value = value;
            darkest = index;
        }
        if value > light_value
        {
            light_value = value;
            lightest = index;
        }
    }
    let as_float = |pixel: Rgba| -> [f32; 4] {
        let [r, g, b, a] = pixel;
        return [f32::from(r), f32::from(g), f32::from(b), f32::from(a)];
    };
    let mut low = as_float(pixels.get(darkest).copied().unwrap_or([0; 4]));
    let mut high = as_float(pixels.get(lightest).copied().unwrap_or([0; 4]));
    for _ in 0..passes
    {
        let indices = nearest_indices(pixels, low, high);
        let (next_low, next_high) = least_squares(pixels, &indices, (low, high));
        let change = next_low.iter().zip(low.iter()).chain(next_high.iter().zip(high.iter())).map(|(now, before)| return (now - before).abs()).fold(0.0_f32, f32::max);
        (low, high) = (next_low, next_high);
        if change < 0.25
        {
            break;
        }
    }
    let ends = quantize_ends(low, high);
    let mut indices = integer_indices(pixels, ends.first, ends.second);
    // The first pixel of a block is its anchor: the card takes only three bits of its index,
    // so it must lie in the first half of the line. Swapping the ends puts it there.
    let Ends { first_high, second_high, low: shared_low, first, second } = ends;
    let (first_high, second_high, first, second) = if indices.first().copied().unwrap_or(0) >= 8
    {
        for index in &mut indices
        {
            *index = 15_u8.saturating_sub(*index);
        }
        (second_high, first_high, second, first)
    }
    else
    {
        (first_high, second_high, first, second)
    };
    let _ = (first, second);
    let mut writer = Writing { bits: 0, at: 0 };
    // Mode 6: six zero bits and then a one.
    writer.put(0x40, 7);
    // Each channel's two ends: red, green, blue and alpha, the first end and then the second.
    for (one, other) in first_high.iter().zip(second_high.iter())
    {
        writer.put(u32::from(*one), 7);
        writer.put(u32::from(*other), 7);
    }
    // The one low bit both ends share.
    writer.put(u32::from(shared_low), 1);
    for index in indices
    {
        writer.put(u32::from(index), 4);
    }
    return writer.done();
}

/// The 16 pixels a BC7 block of mode 6 holds.
#[cfg(test)]
pub(super) fn decode_block(block: &[u8; 16]) -> [Rgba; 16]
{
    let mut reading = Reading { bits: u128::from_le_bytes(*block), at: 0 };
    let mode = reading.take(7);
    if mode != 0x40
    {
        return [[0; 4]; 16];
    }
    let mut first_high = [0_u32; 4];
    let mut second_high = [0_u32; 4];
    for (one, other) in first_high.iter_mut().zip(second_high.iter_mut())
    {
        *one = reading.take(7);
        *other = reading.take(7);
    }
    let shared_low = reading.take(1);
    let value = |high: u32| -> u8 {
        // cast: allow high is seven bits and the shared bit one
        return ((high << 1) | shared_low) as u8;
    };
    let [fr, fg, fb, fa] = first_high;
    let [sr, sg, sb, sa] = second_high;
    let low = [value(fr), value(fg), value(fb), value(fa)];
    let high = [value(sr), value(sg), value(sb), value(sa)];
    let mut pixels = [[0_u8; 4]; 16];
    for pixel in &mut pixels
    {
        let index = reading.take(4);
        let weight = WEIGHTS.get(usize::try_from(index).unwrap_or(0)).copied().unwrap_or(0);
        *pixel = interpolate(low, high, weight);
    }
    return pixels;
}
