//! All icons of a game on one picture, in a few sizes: the graphics card has one
//! texture to look at for all markers, and shrinks none by more than half.

use eframe::egui::{Color32, ColorImage, Rect, pos2};
use crate::capabilities::world_map::MapImage;
use super::fitted::{CELL, FittedIcon, fitted};
use super::redrawn::redrawn;
use std::collections::BTreeMap;

/// How many cells stand beside each other.
const COLUMNS: usize = 8;

/// How many icons are redrawn at the same time.
const THREADS: usize = 4;

/// The sides of a cell, from the largest size to the smallest.
pub(super) const CELL_SIDES: [usize; 3] = [CELL, CELL.div_euclid(2), CELL.div_euclid(4)];

/// Where an icon is on the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct IconPlace
{
    /// The icon as the game paints it, and the dull one, in parts of the sheet.
    pub(super) bright: Rect,
    pub(super) dull: Rect,
}

pub(super) struct IconSheet
{
    /// The same sheet in every size, the largest first.
    pub(super) sizes: [ColorImage; CELL_SIDES.len()],
    pub(super) places: BTreeMap<String, IconPlace>,
}

impl IconSheet
{
    /// Redraw every icon and put it on the sheet. One in which nothing is seen is
    /// left out.
    pub(super) fn of(icons: &BTreeMap<String, MapImage>) -> Self
    {
        let drawn = drawn_at_once(icons);
        let rows = drawn.len().saturating_mul(2).div_ceil(COLUMNS).max(1);
        let mut sheet = ColorImage::new([COLUMNS.saturating_mul(CELL), rows.saturating_mul(CELL)], Color32::TRANSPARENT);
        let mut places = BTreeMap::new();
        for (index, (name, icon)) in drawn.into_iter().enumerate()
        {
            let first = index.saturating_mul(2);
            let [bright, dull] = [(first, &icon.bright), (first.saturating_add(1), &icon.dull)].map(|(cell, image)| {
                put(&mut sheet, cell, image);
                return part_of_sheet(cell, rows);
            });
            places.insert(name, IconPlace { bright, dull });
        }
        let half = halved(&sheet);
        let quarter = halved(&half);
        return Self { sizes: [sheet, half, quarter], places };
    }
}

/// Redraw the icons on a few threads, and keep their order.
pub(super) fn drawn_at_once(icons: &BTreeMap<String, MapImage>) -> Vec<(String, FittedIcon)>
{
    let named: Vec<(&String, &MapImage)> = icons.iter().collect();
    let draw = |part: &[(&String, &MapImage)]| {
        let drawn = part.iter().filter_map(|(name, picture)| return Some(((*name).clone(), fitted(&redrawn(picture)?))));
        return drawn.collect::<Vec<_>>();
    };
    return std::thread::scope(|scope| {
        let parts = named.chunks(named.len().div_ceil(THREADS).max(1));
        let drawing: Vec<_> = parts.map(|part| return scope.spawn(move || return draw(part))).collect();
        // A part whose thread broke off is left out: its categories keep their symbols.
        return drawing.into_iter().filter_map(|part| return part.join().ok()).flatten().collect();
    });
}

fn column_and_row(cell: usize) -> [usize; 2]
{
    return [cell.rem_euclid(COLUMNS), cell.div_euclid(COLUMNS)];
}

fn part_of_sheet(cell: usize, rows: usize) -> Rect
{
    // cast: allow a sheet has a few dozen cells
    let ([column, row], [width, height]) = (column_and_row(cell).map(|at| return at as f32), [COLUMNS, rows].map(|side| return side as f32));
    return Rect::from_min_max(pos2(column / width, row / height), pos2((column + 1.0) / width, (row + 1.0) / height));
}

fn put(sheet: &mut ColorImage, cell: usize, image: &ColorImage)
{
    let [column, row] = column_and_row(cell);
    let width = sheet.width();
    for (line, pixels) in image.pixels.chunks_exact(CELL).enumerate()
    {
        let start = row.saturating_mul(CELL).saturating_add(line).saturating_mul(width).saturating_add(column.saturating_mul(CELL));
        if let Some(own) = sheet.pixels.get_mut(start..start.saturating_add(CELL))
        {
            own.copy_from_slice(pixels);
        }
    }
}

/// The picture at half its size, every pixel the mean of four.
fn halved(image: &ColorImage) -> ColorImage
{
    let size = image.size.map(|side| return side.div_euclid(2));
    let mut pixels = Vec::with_capacity(size[0].saturating_mul(size[1]));
    for row in 0..size[1]
    {
        for column in 0..size[0]
        {
            let (left, top) = (column.saturating_mul(2), row.saturating_mul(2));
            let mut sum = [0_u16; 4];
            for (across, down) in [(0, 0), (1, 0), (0, 1), (1, 1)]
            {
                let at = top.saturating_add(down).saturating_mul(image.width()).saturating_add(left.saturating_add(across));
                let pixel = image.pixels.get(at).copied().unwrap_or(Color32::TRANSPARENT).to_array();
                sum.iter_mut().zip(pixel).for_each(|(sum, part)| *sum = sum.saturating_add(u16::from(part)));
            }
            let [red, green, blue, cover] = sum.map(|part| return u8::try_from(part.saturating_add(2).div_euclid(4)).unwrap_or(u8::MAX));
            pixels.push(Color32::from_rgba_premultiplied(red, green, blue, cover));
        }
    }
    return ColorImage { size, pixels };
}
