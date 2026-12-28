//! A small icon of a game, redrawn large with smooth outlines and steep edges.
//! What is seen of it and what colour it has are enlarged each by itself: the
//! black rim that many icons have is as dark as the nothing around them, so in one
//! picture of both the outline could not be told.

use eframe::egui::{Color32, ColorImage};
use crate::capabilities::world_map::MapImage;
use super::super::map_enlarged::{Patch, PixelArea};

/// The longer side that a redrawn icon has at least, unless it was tiny.
const LEAST_SIDE: usize = 112;

/// How often a picture is doubled at the most.
const MOST_DOUBLINGS: u32 = 3;

/// The empty edge that is put around an icon, so that one that fills its picture
/// has an outline there too.
const EDGE: usize = 2;

/// How far the colours of an icon are carried into the empty ground around it,
/// which is as far as the enlarging looks.
const CARRIED: usize = 8;

/// Up to this cover a pixel counts as not there.
const NOTHING: u8 = 8;

/// An icon ready to be fitted into a cell: premultiplied colours, and how many
/// empty pixels are on each side.
pub(super) struct RedrawnIcon
{
    pub(super) image: ColorImage,
    pub(super) edge: usize,
    pub(super) rim: IconRim,
}

/// What an icon needs around it to be seen on any ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IconRim
{
    /// It has a dark outline of its own, wide enough to be seen on a small marker.
    Own,
    Dark,
    /// It is black, and would vanish on dark ground.
    Light,
}

/// Up to this value of its strongest channel, a pixel is dark.
const DARK: u8 = 70;

/// An outline is wide enough when it is more than this part of the icon's longer side.
/// A thinner one is less than a pixel on a small marker, and nothing is seen of it.
const THIN_OUTLINE: usize = 24;

/// One pixel: its colour, and whether it is known.
type Known = ([f32; 3], bool);

/// The part of an icon in which there is something, with an empty edge around it.
struct EdgedIcon
{
    size: [usize; 2],
    pixels: Vec<[u8; 4]>,
}

impl EdgedIcon
{
    /// None for a picture in which nothing is seen, or whose size is not that of
    /// its pixels.
    fn of(picture: &MapImage) -> Option<Self>
    {
        let [width, height] = [picture.width, picture.height].map(|side| return usize::try_from(side).unwrap_or(0));
        if width == 0 || picture.rgba.len() != width.saturating_mul(height).saturating_mul(4)
        {
            return None;
        }
        let rows: Vec<&[u8]> = picture.rgba.chunks_exact(width.saturating_mul(4)).collect();
        let is_seen = |pixel: &[u8]| return pixel.last().is_some_and(|cover| return *cover > NOTHING);
        let (mut columns, mut lines) = ([usize::MAX, 0], [usize::MAX, 0]);
        for (row, pixels) in rows.iter().enumerate()
        {
            for (column, _) in pixels.chunks_exact(4).enumerate().filter(|(_, pixel)| return is_seen(pixel))
            {
                columns = [columns[0].min(column), columns[1].max(column.saturating_add(1))];
                lines = [lines[0].min(row), lines[1].max(row.saturating_add(1))];
            }
        }
        let size = [columns, lines].map(|[from, to]| return to.saturating_sub(from).saturating_add(EDGE.saturating_mul(2)));
        if lines[1] == 0
        {
            return None;
        }
        let mut pixels = Vec::with_capacity(size[0].saturating_mul(size[1]));
        for row in 0..size[1]
        {
            let line = row.checked_sub(EDGE).map(|row| return row.saturating_add(lines[0])).filter(|row| return *row < lines[1]);
            let line = line.and_then(|row| return rows.get(row)).copied().unwrap_or_default();
            for column in 0..size[0]
            {
                let at = column.checked_sub(EDGE).map(|column| return column.saturating_add(columns[0])).filter(|column| return *column < columns[1]);
                let pixel = at.and_then(|at| return line.chunks_exact(4).nth(at)).and_then(|pixel| return pixel.try_into().ok());
                pixels.push(pixel.unwrap_or_default());
            }
        }
        return Some(Self { size, pixels });
    }

    /// What the icon needs around it, by its outline and by all of it.
    fn rim(&self) -> IconRim
    {
        // A soft edge or a faint shadow is no outline: only what is hardly seen through counts.
        let is_solid = |[_, _, _, cover]: &[u8; 4]| return *cover > u8::MAX.div_euclid(2);
        let is_seen = |at: Option<usize>| return at.and_then(|at| return self.pixels.get(at)).is_some_and(is_solid);
        let is_dark = |[red, green, blue, _]: &[u8; 4]| return *red.max(green).max(blue) <= DARK;
        // How many pixels further in it must still be dark.
        let depth = self.size[0].max(self.size[1]).saturating_sub(EDGE.saturating_mul(2)).div_euclid(THIN_OUTLINE);
        let (mut seen, mut bright, mut outline, mut dark_outline) = (0_usize, 0_usize, 0_usize, 0_usize);
        for (at, pixel) in self.pixels.iter().enumerate().filter(|(_, pixel)| return is_solid(pixel))
        {
            seen = seen.saturating_add(1);
            bright = bright.saturating_add(usize::from(!is_dark(pixel)));
            for step in [1, self.size[0]]
            {
                let inward = step.saturating_mul(depth);
                let sides = [(at.checked_sub(step), at.checked_add(inward)), (at.checked_add(step), at.checked_sub(inward))];
                for (_, within) in sides.into_iter().filter(|(beside, _)| return !is_seen(*beside))
                {
                    let is_wide = within.and_then(|within| return self.pixels.get(within)).is_some_and(is_dark);
                    outline = outline.saturating_add(1);
                    dark_outline = dark_outline.saturating_add(usize::from(is_dark(pixel) && is_wide));
                }
            }
        }
        return match (bright.saturating_mul(12) < seen, dark_outline.saturating_mul(4) > outline.saturating_mul(3))
        {
            (true, _) => IconRim::Light,
            (false, true) => IconRim::Own,
            (false, false) => IconRim::Dark,
        };
    }

    /// What is seen of the icon, as shades of grey.
    fn cover(&self) -> ColorImage
    {
        return ColorImage { size: self.size, pixels: self.pixels.iter().map(|[_, _, _, cover]| return Color32::from_gray(*cover)).collect() };
    }

    /// The colours alone, carried on over the pixels that are not seen.
    fn colors(&self) -> ColorImage
    {
        let mut known: Vec<Known> = Vec::with_capacity(self.pixels.len());
        for [red, green, blue, cover] in &self.pixels
        {
            known.push(([*red, *green, *blue].map(f32::from), *cover > NOTHING));
        }
        for _ in 0..CARRIED
        {
            known = self.carried(&known);
        }
        let pixels = known.into_iter().map(|(color, _)| {
            // cast: allow a mean of bytes is one
            let [red, green, blue] = color.map(|part| return part.round() as u8);
            return Color32::from_rgb(red, green, blue);
        });
        return ColorImage { size: self.size, pixels: pixels.collect() };
    }

    /// Give each pixel without a colour the mean of the neighbours that have one.
    fn carried(&self, known: &[Known]) -> Vec<Known>
    {
        let [width, height] = self.size;
        let around = |at: usize, side: usize| return at.saturating_sub(1)..at.saturating_add(2).min(side);
        let mut next = Vec::with_capacity(known.len());
        for (index, own) in known.iter().enumerate()
        {
            if own.1
            {
                next.push(*own);
                continue;
            }
            let (column, row) = (index.checked_rem(width).unwrap_or(0), index.checked_div(width).unwrap_or(0));
            let (mut sum, mut count) = ([0.0_f32; 3], 0.0_f32);
            for beside in around(row, height).flat_map(|row| return around(column, width).map(move |column| return row.saturating_mul(width).saturating_add(column)))
            {
                if let Some((color, true)) = known.get(beside)
                {
                    count += 1.0;
                    sum.iter_mut().zip(color).for_each(|(sum, part)| *sum += part);
                }
            }
            next.push(if count > 0.0 { (sum.map(|part| return part / count), true) } else { *own });
        }
        return next;
    }
}

/// How often an icon with this longer side is doubled.
fn doublings(longest: usize) -> u32
{
    let mut times = 0_u32;
    let mut side = longest;
    while side < LEAST_SIDE && times < MOST_DOUBLINGS
    {
        side = side.saturating_mul(2);
        times = times.saturating_add(1);
    }
    return times;
}

/// What is seen of the icon, at up to eight times its size. None for a picture in
/// which there is nothing.
pub(super) fn redrawn(picture: &MapImage) -> Option<RedrawnIcon>
{
    let icon = EdgedIcon::of(picture)?;
    let times = doublings(icon.size[0].max(icon.size[1]).saturating_sub(EDGE.saturating_mul(2)));
    let scale = 2_usize.saturating_pow(times);
    let size = icon.size.map(|side| return side.saturating_mul(scale));
    let [width, height] = size.map(|side| return i32::try_from(side).unwrap_or(i32::MAX));
    let area = PixelArea { left: 0, top: 0, width, height };
    let [colors, cover] = [icon.colors(), icon.cover()].map(|part| return Patch::enlarged(&part, area, times, true).image());
    let pixels = colors.pixels.iter().zip(&cover.pixels).map(|(color, cover)| {
        return Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), cover.g());
    });
    return Some(RedrawnIcon { image: ColorImage { size, pixels: pixels.collect() }, edge: EDGE.saturating_mul(scale), rim: icon.rim() });
}
