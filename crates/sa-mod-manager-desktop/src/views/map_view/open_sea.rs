//! What lies around the picture. The window is wider than the map, and the sea
//! goes on to its edges: where the picture's own sea is not of one colour, it
//! goes over into that colour without a seam.

use eframe::egui::{self, Color32, Pos2, Rect, Vec2, lerp, pos2, vec2};
use super::super::super::window::{MapLook, MapPicture};

/// How far the picture's sides go on, as a share of its shorter side.
const SPREAD: f32 = 0.22;

/// Paint the sea on the whole canvas; the picture is drawn over it.
pub(super) fn draw_open_sea(painter: &egui::Painter, picture: &MapPicture, look: MapLook, placed: Rect, no_edge: Color32)
{
    let Some(edge) = picture.edge().map(|edge| return look.graded(edge)) else
    {
        painter.rect_filled(painter.clip_rect(), 0.0, no_edge);
        return;
    };
    painter.rect_filled(painter.clip_rect(), 0.0, edge);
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

fn moved(point: Pos2, by: Vec2) -> Pos2
{
    return pos2(point.x + by.x, point.y + by.y);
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
