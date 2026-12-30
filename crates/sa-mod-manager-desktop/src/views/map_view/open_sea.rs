//! What lies around the picture. The window is wider than the map, and the sea
//! goes on to its edges: where the picture's own sea is not of one colour, it
//! goes over into that colour without a seam.

use eframe::egui::{self, Color32, Pos2, Rect, Vec2, lerp, pos2, vec2};
use super::super::super::window::{MapLook, MapPicture};

/// How far the picture's sides go on, as a share of its shorter side.
const SPREAD: f32 = 0.22;

/// Paint the sea on the whole canvas; the picture is drawn over it. A picture whose pixels
/// are all solid needs no sea under its tiles, and none where they cover the whole canvas.
pub(super) fn draw_open_sea(painter: &egui::Painter, picture: &MapPicture, look: MapLook, placed: Rect, no_edge: Color32)
{
    let clip = painter.clip_rect();
    if picture.is_opaque() && placed.contains_rect(clip)
    {
        // The tiles cover the whole canvas: the sea and the rim lie outside it.
        return;
    }
    let Some(edge) = picture.edge().map(|edge| return look.graded(edge)) else
    {
        painter.rect_filled(clip, 0.0, no_edge);
        return;
    };
    if picture.is_opaque()
    {
        paint_around(painter, clip, placed, edge);
    }
    else
    {
        painter.rect_filled(clip, 0.0, edge);
    }
    let Some(rim) = picture.rim() else
    {
        return;
    };
    // Begun a pixel inside, so that no line is left between the two.
    let inner = placed.shrink(1.0);
    let spread = placed.size().min_elem() * SPREAD;
    let mut sea = egui::Mesh::default();
    for (colors, from, to, out) in [
        (&rim.top, inner.left_top(), inner.right_top(), vec2(0.0, -spread)),
        (&rim.bottom, inner.left_bottom(), inner.right_bottom(), vec2(0.0, spread)),
        (&rim.left, inner.left_top(), inner.left_bottom(), vec2(-spread, 0.0)),
        (&rim.right, inner.right_top(), inner.right_bottom(), vec2(spread, 0.0)),
    ]
    {
        let last = colors.len().saturating_sub(1).max(1);
        let points: Vec<(Pos2, Color32)> = colors
            .iter()
            .enumerate()
            .map(|(index, color)| {
                // cast: allow a side has a few dozen parts
                let along = index as f32 / last as f32;
                return (pos2(lerp(from.x..=to.x, along), lerp(from.y..=to.y, along)), look.graded(*color));
            })
            .collect();
        for pair in points.windows(2)
        {
            if let [(one, one_color), (other, other_color)] = pair
            {
                quad(&mut sea, [(*one, *one_color), (*other, *other_color), (moved(*one, out), edge), (moved(*other, out), edge)]);
            }
        }
        // The corner beyond the end of the side, shared by top and bottom only.
        for (end, aside) in [(points.first(), -spread), (points.last(), spread)]
        {
            if let Some((corner, color)) = end.filter(|_| return out.x == 0.0)
            {
                let around = [vec2(aside, 0.0), out, vec2(aside, out.y)].map(|by| return (moved(*corner, by), edge));
                let [beside, beyond, across] = around;
                quad(&mut sea, [(*corner, *color), beside, beyond, across]);
            }
        }
    }
    painter.add(sea);
}

/// Paint the sea in the strips of the canvas around the picture: the picture's tiles
/// cover all that lies within it.
fn paint_around(painter: &egui::Painter, clip: Rect, placed: Rect, color: Color32)
{
    let inner = placed.intersect(clip);
    if inner.width() <= 0.0 || inner.height() <= 0.0
    {
        painter.rect_filled(clip, 0.0, color);
        return;
    }
    if inner.min.y > clip.min.y
    {
        painter.rect_filled(Rect::from_min_max(clip.min, pos2(clip.max.x, inner.min.y)), 0.0, color);
    }
    if inner.max.y < clip.max.y
    {
        painter.rect_filled(Rect::from_min_max(pos2(clip.min.x, inner.max.y), clip.max), 0.0, color);
    }
    if inner.min.x > clip.min.x
    {
        painter.rect_filled(Rect::from_min_max(pos2(clip.min.x, inner.min.y), pos2(inner.min.x, inner.max.y)), 0.0, color);
    }
    if inner.max.x < clip.max.x
    {
        painter.rect_filled(Rect::from_min_max(pos2(inner.max.x, inner.min.y), pos2(clip.max.x, inner.max.y)), 0.0, color);
    }
}

fn moved(point: Pos2, by: Vec2) -> Pos2
{
    return pos2(point.x + by.x, point.y + by.y);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::world_map::MapImage;
    use crate::window::MapPicture;

    fn picture(alpha: u8) -> MapPicture
    {
        let pixels = (0..64 * 64).flat_map(|_| return [40_u8, 80, 120, alpha]).collect();
        return MapPicture::build(&MapImage { width: 64, height: 64, rgba: pixels }).expect("a picture");
    }

    /// How many shapes the sea is painted with inside this clip.
    fn shapes(picture: &MapPicture, placed: Rect, clip: Rect) -> usize
    {
        let context = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))), ..Default::default() };
        let output = context.run(input, |context| {
            let painter = context.layer_painter(egui::LayerId::background()).with_clip_rect(clip);
            draw_open_sea(&painter, picture, MapLook::Original, placed, Color32::BLACK);
        });
        return output.shapes.len();
    }

    #[test]
    fn a_solid_picture_that_covers_the_canvas_needs_no_sea_under_it()
    {
        let clip = Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 150.0));
        let covering = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
        assert_eq!(shapes(&picture(255), covering, clip), 0, "the tiles cover the sea and the rim");
        // A picture smaller than the canvas, or one that shows through, still has its sea.
        let inside = Rect::from_min_size(pos2(50.0, 40.0), vec2(100.0, 80.0));
        assert!(shapes(&picture(255), inside, clip) > 0);
        assert!(shapes(&picture(128), covering, clip) > 0);
    }
}

/// Four corners, row by row, as two triangles.
fn quad(mesh: &mut egui::Mesh, corners: [(Pos2, Color32); 4])
{
    let base = u32::try_from(mesh.vertices.len()).unwrap_or(0);
    for (corner, color) in corners
    {
        mesh.colored_vertex(corner, color);
    }
    let [one, two, three, four] = [0, 1, 2, 3].map(|corner: u32| return base.saturating_add(corner));
    mesh.add_triangle(one, two, four);
    mesh.add_triangle(one, four, three);
}
