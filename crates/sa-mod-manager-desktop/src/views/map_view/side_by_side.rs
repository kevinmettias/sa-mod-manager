//! The land of places of any game, such as an island of one and a district of another, drawn
//! side by side at the same scale so that their shapes and sizes can be compared.

use eframe::egui::{self, Align2, Color32, ColorImage, FontId, Pos2, Rect, TextureHandle, TextureOptions, pos2, vec2};

use super::super::super::theme::colors;
use super::super::super::window::LandShape;

/// The same colours as a land laid over the open map, so that a place looks the same here.
const GROUND: Color32 = Color32::from_rgba_premultiplied(78, 24, 60, 190);
const EDGE: Color32 = Color32::from_rgb(255, 208, 238);
/// The space between two places, and the height of the name below each.
const GAP: f32 = 24.0;
const LABEL: f32 = 22.0;

/// One place in the comparison: its name, the stencil of its land, and its size where known.
pub(super) struct Compared
{
    pub(super) name: String,
    pub(super) shape: LandShape,
    pub(super) size_km2: Option<f64>,
}

/// Where each place is drawn, in the order given, all at one number of metres to a point. They
/// stand on one line at the bottom, the tallest on top.
pub(super) fn layout(entries: &[Compared], area: Rect) -> Vec<Rect>
{
    let Some(first) = entries.first() else
    {
        return Vec::new();
    };
    let _ = first;
    let height = (area.height() - LABEL).max(1.0);
    let tallest = entries.iter().map(|entry| return entry.shape.metres[1]).fold(0.0_f64, f64::max).max(1.0e-6);
    // A number of metres to a point: enough for the tallest, and for all side by side.
    let mut scale = tallest / f64::from(height);
    let wide: f64 = entries.iter().map(|entry| return entry.shape.metres[0]).sum();
    // cast: allow a few places are compared at once
    let gaps = GAP * (entries.len().saturating_sub(1)) as f32;
    let room = f64::from((area.width() - gaps).max(1.0));
    scale = scale.max(wide / room);
    let mut left = area.left();
    return entries
        .iter()
        .map(|entry| {
            // cast: allow a place is some ten kilometres wide and drawn on some thousand points
            let width = ((entry.shape.metres[0] / scale) as f32).max(1.0);
            let tall = ((entry.shape.metres[1] / scale) as f32).max(1.0);
            let rect = Rect::from_min_size(pos2(left, area.bottom() - LABEL - tall), vec2(width, tall));
            left += width + GAP;
            return rect;
        })
        .collect();
}

/// Draw the places side by side in `area`, each with its name and size below it.
pub(super) fn draw_side_by_side(ui: &egui::Ui, area: Rect, entries: &[Compared])
{
    let painter = ui.painter_at(area);
    let ink = colors(ui).text;
    let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    for (entry, rect) in entries.iter().zip(layout(entries, area))
    {
        let texture = texture_of(ui.ctx(), entry);
        painter.image(texture.id(), rect, whole, Color32::WHITE);
        let label = match entry.size_km2
        {
            Some(size) => format!("{} \u{b7} {size:.2} km\u{b2}", entry.name),
            None => entry.name.clone(),
        };
        painter.text(pos2(rect.center().x, rect.bottom() + 4.0), Align2::CENTER_TOP, label, FontId::proportional(13.0), ink);
    }
}

/// The texture of one stencil, with a line along its edge, kept while the window is open.
fn texture_of(context: &egui::Context, entry: &Compared) -> TextureHandle
{
    let [width, height] = entry.shape.cells;
    let count = entry.shape.is_land.iter().filter(|is_land| return **is_land).count();
    let id = egui::Id::new(("side_by_side_of", &entry.name, width, height, count, entry.shape.metres.map(f64::to_bits)));
    if let Some(kept) = context.data(|data| return data.get_temp::<TextureHandle>(id))
    {
        return kept;
    }
    let picture = picture_of(&entry.shape);
    let texture = context.load_texture(format!("side by side of {}", entry.name), picture, TextureOptions::NEAREST);
    context.data_mut(|data| data.insert_temp(id, texture.clone()));
    return texture;
}

/// The stencil as a picture: its land inside and a line along its edge.
fn picture_of(shape: &LandShape) -> ColorImage
{
    let [width, height] = shape.cells;
    let is_land = |column: Option<usize>, row: Option<usize>| {
        let (Some(column), Some(row)) = (column.filter(|column| return *column < width), row.filter(|row| return *row < height)) else
        {
            return false;
        };
        return row.checked_mul(width).and_then(|start| return shape.is_land.get(start.checked_add(column)?)).copied().unwrap_or(false);
    };
    let mut pixels = Vec::with_capacity(shape.is_land.len());
    for row in 0..height
    {
        for column in 0..width
        {
            let around = [(column.checked_sub(1), Some(row)), (column.checked_add(1), Some(row)), (Some(column), row.checked_sub(1)), (Some(column), row.checked_add(1))];
            let color = match is_land(Some(column), Some(row))
            {
                false => Color32::TRANSPARENT,
                true if around.iter().all(|(column, row)| return is_land(*column, *row)) => GROUND,
                true => EDGE,
            };
            pixels.push(color);
        }
    }
    return ColorImage { size: shape.cells, pixels };
}

#[cfg(test)]
mod tests
{
    #![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

    use super::*;

    fn shape(is_land: &[bool], cells: [usize; 2], metres: [f64; 2]) -> LandShape
    {
        return LandShape { cells, is_land: is_land.to_vec(), metres };
    }

    fn place(name: &str, metres: [f64; 2]) -> Compared
    {
        return Compared { name: name.to_string(), shape: shape(&[true; 4], [2, 2], metres), size_km2: None };
    }

    #[test]
    fn places_stand_side_by_side_at_one_scale()
    {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(900.0, 300.0));
        let entries = [place("Long", [2000.0, 1000.0]), place("Short", [1000.0, 1000.0]), place("Tall", [500.0, 500.0])];
        let rects = layout(&entries, area);
        assert_eq!(rects.len(), 3);
        // The same metres to a point for all: twice as wide is twice as many points.
        let unit = f64::from(rects[0].height()) / 1000.0;
        assert!((f64::from(rects[0].width()) / 2000.0 - unit).abs() < 1e-4);
        assert!((f64::from(rects[2].height()) / 500.0 - unit).abs() < 1e-4, "a smaller place is smaller by the same scale");
        for (entry, rect) in entries.iter().zip(&rects)
        {
            assert!((f64::from(rect.width()) - entry.shape.metres[0] * unit).abs() < 0.01, "{}: {rect:?}", entry.name);
            assert!((f64::from(rect.height()) - entry.shape.metres[1] * unit).abs() < 0.01, "{}: {rect:?}", entry.name);
        }
        assert!(rects.windows(2).all(|two| return match two { [one, other] => other.left() >= one.right(), _ => true }), "in a row, none over another");
        assert!(rects.iter().all(|rect| return rect.left() >= area.left() - 0.01 && rect.right() <= area.right() + 0.01 && rect.top() >= area.top() - 0.01 && rect.bottom() <= area.bottom() + 0.01));
    }

    #[test]
    fn many_places_side_by_side_fit_the_width()
    {
        let area = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0));
        let entries = [place("One", [3000.0, 1000.0]), place("Two", [3000.0, 1000.0]), place("Three", [3000.0, 1000.0])];
        let rects = layout(&entries, area);
        let last = rects.last().copied().expect("three places");
        assert!(last.right() <= area.right() + 0.01, "{last:?} fits {area:?}");
        assert!((rects[0].width() - rects[1].width()).abs() < 0.01 && (rects[1].width() - rects[2].width()).abs() < 0.01);
        assert!(layout(&[], area).is_empty());
    }

    #[test]
    fn the_edge_of_a_place_is_a_line_and_what_is_inside_is_the_ground()
    {
        let small = picture_of(&shape(&[true; 4], [2, 2], [1.0, 1.0]));
        assert!(small.pixels.iter().all(|pixel| return *pixel == EDGE), "every cell of a small square is its edge");
        let mut land = vec![true; 9];
        land[4] = false;
        let ring = picture_of(&shape(&land, [3, 3], [3.0, 3.0]));
        assert_eq!(ring.pixels[4], Color32::TRANSPARENT, "a hole in the middle is seen through");
        let big = picture_of(&shape(&[true; 9], [3, 3], [3.0, 3.0]));
        assert_eq!(big.pixels[4], GROUND);
        assert_eq!(big.pixels[0], EDGE);
    }
}
