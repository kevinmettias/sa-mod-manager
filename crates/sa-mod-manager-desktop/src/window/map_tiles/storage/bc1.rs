//! BC1 blocks: two RGB565 colours and two bits for each pixel to choose one of four shades
//! between them. The fast way to keep a tile small, and the one whose colours show the loss;
//! it keeps no alpha but one bit, so a tile that shows through is drawn as it is.

#![allow(clippy::arithmetic_side_effects)]

/// One pixel as the bytes of its colour: red, green, blue and alpha.
pub(super) type Rgba = [u8; 4];

/// How far along the line the two-bit index of a pixel takes it, of 64: the first colour,
/// the second, a third of the way, and two thirds of the way.
const WEIGHTS: [u32; 4] = [0, 64, 21, 43];

fn pack(colour: [u8; 3]) -> u16
{
    let [r, g, b] = colour;
    let red = u32::from(r) >> 3;
    let green = u32::from(g) >> 2;
    let blue = u32::from(b) >> 3;
    // cast: allow five, six and five bits make sixteen
    return ((red << 11) | (green << 5) | blue) as u16;
}

fn unpack(colour: u16) -> [u8; 3]
{
    let red = u32::from((colour >> 11) & 0x1F);
    let green = u32::from((colour >> 5) & 0x3F);
    let blue = u32::from(colour & 0x1F);
    // cast: allow five and six bits widened to eight
    return [u8::try_from((red << 3) | (red >> 2)).unwrap_or(0), u8::try_from((green << 2) | (green >> 4)).unwrap_or(0), u8::try_from((blue << 3) | (blue >> 2)).unwrap_or(0)];
}

/// The four colours the card builds from two ends.
fn palette(first: [u8; 3], second: [u8; 3]) -> [[u8; 3]; 4]
{
    let between = |a: u8, b: u8, of_three: u32| -> u8 {
        // cast: allow the channels are small
        return ((u32::from(a) * 3_u32.saturating_sub(of_three) + u32::from(b) * of_three) / 3) as u8;
    };
    let [ar, ag, ab] = first;
    let [br, bg, bb] = second;
    let third = [between(ar, br, 1), between(ag, bg, 1), between(ab, bb, 1)];
    let fourth = [between(ar, br, 2), between(ag, bg, 2), between(ab, bb, 2)];
    return [first, second, third, fourth];
}

/// Where every pixel is among the four shades of a block.
fn indices_of(pixels: &[Rgba; 16], first: [u8; 3], second: [u8; 3]) -> [u8; 16]
{
    let shades = palette(first, second);
    let mut indices = [0_u8; 16];
    for (slot, pixel) in indices.iter_mut().zip(pixels.iter())
    {
        let [r, g, b, _] = *pixel;
        let mut best = (u32::MAX, 0_u8);
        for (index, shade) in shades.iter().enumerate()
        {
            let error = rgb_error([r, g, b], *shade);
            if error < best.0
            {
                best = (error, u8::try_from(index).unwrap_or(0));
            }
        }
        *slot = best.1;
    }
    return indices;
}

fn rgb_error([r, g, b]: [u8; 3], [sr, sg, sb]: [u8; 3]) -> u32
{
    let dr = u32::from(r.abs_diff(sr));
    let dg = u32::from(g.abs_diff(sg));
    let db = u32::from(b.abs_diff(sb));
    return dr * dr + dg * dg + db * db;
}

/// One BC1 block of 16 pixels.
pub(super) fn encode_block(pixels: &[Rgba; 16]) -> [u8; 8]
{
    let shade = |channel: usize| -> (u8, u8) {
        let values = pixels.iter().filter_map(|pixel| return pixel.get(channel).copied());
        let low = values.clone().min().unwrap_or(0);
        let high = values.max().unwrap_or(0);
        return (low, high);
    };
    let (min_r, max_r) = shade(0);
    let (min_g, max_g) = shade(1);
    let (min_b, max_b) = shade(2);
    let low = [min_r, min_g, min_b];
    let high = [max_r, max_g, max_b];
    // Fit the ends to the pixels that chose each shade, a few times.
    let (mut first, mut second) = (low, high);
    for _ in 0..3
    {
        let indices = indices_of(pixels, first, second);
        let (mut a, mut b, mut d) = (0_i64, 0_i64, 0_i64);
        let mut sum_low = [0_i64; 3];
        let mut sum_high = [0_i64; 3];
        for (pixel, index) in pixels.iter().zip(indices.iter())
        {
            let weight = i64::from(WEIGHTS.get(usize::from(*index)).copied().unwrap_or(0));
            let (here, there) = (64 - weight, weight);
            a += here * here;
            b += here * there;
            d += there * there;
            for channel in 0..3
            {
                let value = i64::from(pixel.get(channel).copied().unwrap_or(0));
                if let Some(sum) = sum_low.get_mut(channel)
                {
                    *sum += here * value;
                }
                if let Some(sum) = sum_high.get_mut(channel)
                {
                    *sum += there * value;
                }
            }
        }
        let determinant = a * d - b * b;
        if determinant == 0
        {
            break;
        }
        let fit = |channel: usize| -> (u8, u8) {
            let y0 = sum_low.get(channel).copied().unwrap_or(0);
            let y1 = sum_high.get(channel).copied().unwrap_or(0);
            let one = ((y0 * d - y1 * b) * 64 / determinant).clamp(0, 255);
            let other = ((a * y1 - b * y0) * 64 / determinant).clamp(0, 255);
            // cast: allow the values lie between 0 and 255
            return (one as u8, other as u8);
        };
        let (one_r, other_r) = fit(0);
        let (one_g, other_g) = fit(1);
        let (one_b, other_b) = fit(2);
        first = [one_r, one_g, one_b];
        second = [other_r, other_g, other_b];
    }
    let (mut first_565, mut second_565) = (pack(first), pack(second));
    if first_565 < second_565
    {
        (first_565, second_565) = (second_565, first_565);
    }
    else if first_565 == second_565
    {
        // Equal ends mean the card reads the block as the three-colour mode: keep it apart by one.
        if second_565 > 0
        {
            second_565 = second_565.saturating_sub(1);
        }
    }
    let (one, other) = (unpack(first_565), unpack(second_565));
    let indices = indices_of(pixels, one, other);
    let mut packed = 0_u32;
    for (index, value) in indices.iter().enumerate()
    {
        let shift = u32::try_from(index.saturating_mul(2)).unwrap_or(0);
        packed |= u32::from(*value & 3).wrapping_shl(shift);
    }
    let [a, b] = first_565.to_le_bytes();
    let [c, d] = second_565.to_le_bytes();
    let [e, f, g, h] = packed.to_le_bytes();
    return [a, b, c, d, e, f, g, h];
}

/// The 16 pixels a BC1 block holds.
#[cfg(test)]
pub(super) fn decode_block(block: &[u8; 8]) -> [Rgba; 16]
{
    let [a, b, c, d, e, f, g, h] = *block;
    let first = u16::from_le_bytes([a, b]);
    let second = u16::from_le_bytes([c, d]);
    let packed = u32::from_le_bytes([e, f, g, h]);
    let shades = palette(unpack(first), unpack(second));
    let mut pixels = [[0_u8; 4]; 16];
    for (index, slot) in pixels.iter_mut().enumerate()
    {
        let shift = u32::try_from(index.saturating_mul(2)).unwrap_or(0);
        let choice = packed.wrapping_shr(shift) & 3;
        if let Some([r, g, b]) = shades.get(usize::try_from(choice).unwrap_or(0)).copied()
        {
            *slot = [r, g, b, 255];
        }
    }
    return pixels;
}
