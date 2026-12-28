//! A redrawn icon in a square cell: as large as all others, with a rim around it
//! that sets it off from any ground, bright or dull.

use eframe::egui::{Color32, ColorImage};
use super::redrawn::{IconRim, RedrawnIcon};

/// The side of a cell at the largest size, in pixels.
pub(super) const CELL: usize = 128;

/// The longer side of the icon in its cell. The rim needs the rest.
pub(super) const INNER: usize = 108;

/// How far the rim reaches, in pixels of the largest size, before it fades over as many.
/// A small marker shows about a fifth of that, so less would not be seen there.
const RIM: usize = 5;

impl IconRim
{
    /// The shade of grey, and how much of the ground it covers.
    fn shade(self) -> [f32; 2]
    {
        return match self
        {
            Self::Own => [0.0, 0.0],
            Self::Dark => [0.0, 0.82],
            Self::Light => [232.0, 0.9],
        };
    }
}

const CHANNELS: usize = 4;

type Pixel = [f32; CHANNELS];

/// How much each pixel of a line counts for one pixel of the resized line.
type Shares = Vec<(usize, f32)>;

/// Where a side of `wanted` pixels gets each of its pixels from, on a line that has
/// `length` pixels from `start` on.
fn shares(start: usize, length: usize, wanted: usize) -> Vec<Shares>
{
    // cast: allow sides of icons are small
    let ratio = length as f32 / wanted.max(1) as f32;
    let reach = ratio.max(1.0);
    let mut all = Vec::with_capacity(wanted);
    for at in 0..wanted
    {
        // cast: allow sides of icons are small
        let middle = (at as f32 + 0.5) * ratio + start as f32 - 0.5;
        // cast: allow a negative place becomes the first one
        let (first, last) = ((middle - reach).ceil().max(0.0) as usize, (middle + reach).floor().max(0.0) as usize);
        // cast: allow sides of icons are small
        let weighed = (first..=last).map(|from| return (from, 1.0 - (from as f32 - middle).abs() / reach));
        let own: Shares = weighed.filter(|(_, share)| return *share > 0.0).collect();
        let whole: f32 = own.iter().map(|(_, share)| return *share).sum();
        all.push(own.into_iter().map(|(from, share)| return (from, share / whole.max(f32::EPSILON))).collect());
    }
    return all;
}

fn weighed(shares: &Shares, pixel: impl Fn(usize) -> Pixel) -> Pixel
{
    let mut sum = Pixel::default();
    for (from, share) in shares
    {
        sum.iter_mut().zip(pixel(*from)).for_each(|(sum, part)| *sum += part * share);
    }
    return sum;
}

/// The icon alone, in the middle of its cell.
fn placed(icon: &RedrawnIcon) -> Vec<Pixel>
{
    let [width, height] = icon.image.size;
    let own = [width, height].map(|side| return side.saturating_sub(icon.edge.saturating_mul(2)).max(1));
    let longest = own[0].max(own[1]);
    let inner = own.map(|side| return side.saturating_mul(INNER).checked_div(longest).unwrap_or(INNER).max(1));
    let (across, down) = (shares(icon.edge, own[0], inner[0]), shares(icon.edge, own[1], inner[1]));
    let source = |column: usize, row: usize| {
        let pixel = icon.image.pixels.get(row.saturating_mul(width).saturating_add(column)).copied();
        return pixel.unwrap_or(Color32::TRANSPARENT).to_array().map(f32::from);
    };
    let mut narrow = Vec::with_capacity(inner[0].saturating_mul(height));
    for row in 0..height
    {
        narrow.extend(across.iter().map(|shares| return weighed(shares, |column| return source(column, row))));
    }
    let [left, top] = inner.map(|side| return CELL.saturating_sub(side).div_euclid(2));
    let mut cell = vec![Pixel::default(); CELL.saturating_mul(CELL)];
    for (row, shares) in down.iter().enumerate()
    {
        let start = row.saturating_add(top).saturating_mul(CELL).saturating_add(left);
        for (column, pixel) in cell.iter_mut().skip(start).take(inner[0]).enumerate()
        {
            *pixel = weighed(shares, |row| return narrow.get(row.saturating_mul(inner[0]).saturating_add(column)).copied().unwrap_or_default());
        }
    }
    return cell;
}

/// How much of the rim is at each pixel: the icon's shape, wider by the rim and soft.
/// It lies around what is solid, over the faint shadow that some icons have.
fn rim(cell: &[Pixel]) -> Vec<f32>
{
    let cover: Vec<f32> = cell.iter().map(|pixel| return ((pixel[3] / 255.0 - 0.3) / 0.4).clamp(0.0, 1.0)).collect();
    let round = |line: &dyn Fn(usize) -> f32, at: usize| {
        let reach = at.saturating_sub(RIM)..at.saturating_add(RIM).saturating_add(1).min(CELL);
        return reach.map(line).fold(0.0_f32, f32::max);
    };
    let mean = |line: &dyn Fn(usize) -> f32, at: usize| {
        let reach = at.saturating_sub(RIM)..at.saturating_add(RIM).saturating_add(1);
        // cast: allow a handful of pixels
        return reach.clone().map(line).sum::<f32>() / reach.len().max(1) as f32;
    };
    let mut shape = cover;
    for step in [&round as &dyn Fn(&dyn Fn(usize) -> f32, usize) -> f32, &mean]
    {
        for is_across in [true, false]
        {
            let mut next = Vec::with_capacity(shape.len());
            for index in 0..shape.len()
            {
                let (row, column) = (index.div_euclid(CELL), index.rem_euclid(CELL));
                let along = |at: usize| {
                    let place = if is_across { row.saturating_mul(CELL).saturating_add(at) } else { at.saturating_mul(CELL).saturating_add(column) };
                    return if at < CELL { shape.get(place).copied().unwrap_or(0.0) } else { 0.0 };
                };
                next.push(step(&along, if is_across { column } else { row }));
            }
            shape = next;
        }
    }
    return shape;
}

/// A cell of the sheet twice: as the game paints the icon, and dull.
pub(super) struct FittedIcon
{
    pub(super) bright: ColorImage,
    pub(super) dull: ColorImage,
}

pub(super) fn fitted(icon: &RedrawnIcon) -> FittedIcon
{
    let cell = placed(icon);
    let (rim, [shade, strength]) = (rim(&cell), icon.rim.shade());
    let image = |paint: &dyn Fn(&Pixel) -> Pixel, light: f32| {
        let pixels = cell.iter().zip(&rim).map(|(pixel, rim)| {
            let [red, green, blue, cover] = paint(pixel);
            // What the icon leaves of the pixel, the rim takes.
            let share = (1.0 - cover / 255.0) * rim * strength;
            let grey = shade * light * share;
            // cast: allow the value is rounded and kept between 0 and 255
            let [red, green, blue, whole] = [red + grey, green + grey, blue + grey, cover + 255.0 * share].map(|part| return part.round().clamp(0.0, 255.0) as u8);
            return Color32::from_rgba_premultiplied(red, green, blue, whole);
        });
        return ColorImage { size: [CELL, CELL], pixels: pixels.collect() };
    };
    // Black stays black and white becomes a middle grey, but a dark red is not lost.
    let dulled = |[red, green, blue, cover]: &Pixel| {
        let grey = red * 0.3 + green * 0.59 + blue * 0.11;
        let full = cover.max(1.0);
        let [red, green, blue] = [red, green, blue].map(|part| return ((grey * 0.72 + part * 0.28) / full).clamp(0.0, 1.0).powf(0.7) * full * 0.82);
        return [red, green, blue, *cover];
    };
    return FittedIcon { bright: image(&|pixel| return *pixel, 1.0), dull: image(&dulled, 0.55) };
}
