use super::{decode_dxt1, decode_dxt3, decode_dxt5, dxt1_palette, four_color_palette};

const SIZES: [(usize, usize); 6] = [(1, 1), (4, 4), (5, 3), (16, 8), (13, 10), (64, 7)];

/// Bytes that look random but are the same on every run.
fn noise(len: usize) -> Vec<u8>
{
    let mut state = 0x1234_5678u32;
    return (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            return state.to_le_bytes()[0];
        })
        .collect();
}

/// The block that holds a pixel.
fn block_at<const BLOCK_BYTES: usize>(
    data: &[u8],
    width: usize,
    x: usize,
    y: usize,
) -> &[u8; BLOCK_BYTES]
{
    let index = (y / 4).saturating_mul(width.div_ceil(4)).saturating_add(x / 4);
    return data.as_chunks().0.get(index).expect("a block for the pixel");
}

/// The palette colour of one pixel. The last four bytes of a colour block
/// hold a row of selectors each, two bits per pixel.
fn palette_color(palette: [[u8; 4]; 4], color_block: &[u8], x: usize, y: usize) -> [u8; 4]
{
    let row = color_block.get(4..).and_then(|rows| return rows.get(y % 4)).expect("a selector row");
    let selectors = [row & 3, (row >> 2) & 3, (row >> 4) & 3, row >> 6];
    let selector = selectors.get(x % 4).expect("four pixels in a row");
    return *palette.get(usize::from(*selector)).expect("four colours");
}

/// The DXT1 definition written pixel by pixel, to check the row decoder.
fn reference_dxt1_pixel(data: &[u8], width: usize, x: usize, y: usize) -> [u8; 4]
{
    let block = block_at::<8>(data, width, x, y);
    return palette_color(dxt1_palette(block), block, x, y);
}

/// The DXT3 definition written pixel by pixel, to check the row decoder.
fn reference_dxt3_pixel(data: &[u8], width: usize, x: usize, y: usize) -> [u8; 4]
{
    let (alpha, color) = block_at::<16>(data, width, x, y).split_at(8);
    // Two bytes a row, the left pixel in the low half of a byte.
    let byte = *alpha.get((y % 4).saturating_mul(2).saturating_add(x % 4 / 2)).expect("two bytes a row");
    let step = if x.is_multiple_of(2) { byte & 15 } else { byte >> 4 };
    let [red, green, blue, _] = palette_color(four_color_palette(color), color, x, y);
    return [red, green, blue, step.saturating_mul(17)];
}

/// The DXT5 definition written pixel by pixel, to check the row decoder.
fn reference_dxt5_pixel(data: &[u8], width: usize, x: usize, y: usize) -> [u8; 4]
{
    let (alpha, color) = block_at::<16>(data, width, x, y).split_at(8);
    let [first, second, selectors @ ..] = alpha else { panic!("two levels and the selectors") };
    // Three bits per pixel, starting anywhere in the six selector bytes.
    let first_bit = (y % 4).saturating_mul(4).saturating_add(x % 4).saturating_mul(3);
    let selector: u8 = selectors
        .iter()
        .flat_map(|byte| return [0, 1, 2, 3, 4, 5, 6, 7].map(|bit| return (byte >> bit) & 1))
        .skip(first_bit)
        .zip([1, 2, 4])
        .filter_map(|(bit, value)| return (bit == 1).then_some(value))
        .sum();
    let (first, second) = (u32::from(*first), u32::from(*second));
    let step = u32::from(selector).saturating_sub(1);
    let mix = |steps: u32| {
        return first
            .saturating_mul(steps.saturating_sub(step))
            .saturating_add(second.saturating_mul(step));
    };
    let alpha = match selector
    {
        0 => first,
        1 => second,
        _ if first > second => mix(7) / 7,
        6 => 0,
        7 => 255,
        _ => mix(5) / 5,
    };
    let [red, green, blue, _] = palette_color(four_color_palette(color), color, x, y);
    return [red, green, blue, u8::try_from(alpha).expect("alpha fits")];
}

fn check_every_pixel(
    block_bytes: usize,
    decode: impl Fn(&[u8], u32, u32) -> Vec<u8>,
    reference: impl Fn(&[u8], usize, usize, usize) -> [u8; 4],
)
{
    for (width, height) in SIZES
    {
        let blocks = width.div_ceil(4).saturating_mul(height.div_ceil(4));
        let data = noise(blocks.saturating_mul(block_bytes));
        let rgba = decode(
            &data,
            u32::try_from(width).expect("width"),
            u32::try_from(height).expect("height"),
        );
        let row_bytes = width.saturating_mul(4);
        assert_eq!(rgba.len(), row_bytes.saturating_mul(height));
        for (y, row) in rgba.chunks_exact(row_bytes).enumerate()
        {
            for (x, pixel) in row.chunks_exact(4).enumerate()
            {
                assert_eq!(
                    pixel,
                    reference(&data, width, x, y),
                    "{width}x{height} at {x},{y}"
                );
            }
        }
    }
}

#[test]
fn dxt1_rows_match_the_block_definition_at_any_size()
{
    check_every_pixel(
        8,
        |data, width, height| decode_dxt1(data, width, height).expect("decode"),
        reference_dxt1_pixel,
    );
}

#[test]
fn dxt3_rows_match_the_block_definition_at_any_size()
{
    check_every_pixel(
        16,
        |data, width, height| decode_dxt3(data, width, height).expect("decode"),
        reference_dxt3_pixel,
    );
}

#[test]
fn dxt5_rows_match_the_block_definition_at_any_size()
{
    check_every_pixel(
        16,
        |data, width, height| decode_dxt5(data, width, height).expect("decode"),
        reference_dxt5_pixel,
    );
}

#[test]
fn only_dxt1_has_a_transparent_fourth_colour()
{
    // Equal endpoints and every pixel on the fourth colour.
    let color = [0x00, 0xf8, 0x00, 0xf8, 0xff, 0xff, 0xff, 0xff];
    let dxt1 = decode_dxt1(&color, 4, 4).expect("decode DXT1");
    assert_eq!(dxt1, [0, 0, 0, 0].repeat(16));
    let block = [[255, 255, 0, 0, 0, 0, 0, 0], color].concat();
    let dxt5 = decode_dxt5(&block, 4, 4).expect("decode DXT5");
    assert_eq!(dxt5, [255, 0, 0, 255].repeat(16));
}

#[test]
fn short_data_is_refused_and_an_empty_image_is_accepted()
{
    assert!(decode_dxt1(&[0; 7], 4, 4).is_err());
    assert!(decode_dxt5(&[0; 15], 4, 4).is_err());
    assert_eq!(decode_dxt1(&[], 0, 4), Ok(Vec::new()));
    assert_eq!(decode_dxt5(&[], 4, 0), Ok(Vec::new()));
}
