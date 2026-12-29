//! The land of another game over the open map, at the same scale. It stays in the middle of
//! what is seen, so moving the map lays it over another place.

use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, pos2, vec2};

use super::flight_canvas::Sight;
use super::super::super::window::{MapPanelState, ShownMap};
use crate::capabilities::world_map::measures::surface_in_words;

/// Both have to be told from streets, sea and the marks of any game, on a dark map and in a
/// picture of the world.
const GROUND: Color32 = Color32::from_rgba_premultiplied(78, 24, 60, 88);
const EDGE: Color32 = Color32::from_rgb(255, 208, 238);
const WHOLE: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));

pub(super) fn draw_laid_land(painter: &Painter, panel: &mut MapPanelState, map: &ShownMap, (canvas, placed): (Rect, Rect))
{
    let Some([across, _]) = map.sides_in_metres().filter(|[across, _]| return *across > 0.0) else
    {
        return;
    };
    let room = panel.room_beside_card(canvas);
    let Some((texture, metres)) = panel.other_lands.laid_texture(painter.ctx(), [GROUND, EDGE]) else
    {
        return;
    };
    // cast: allow a world is some ten kilometres wide, and is drawn on some thousand points
    let [wide, high] = metres.map(|metres| return (metres / across) as f32 * placed.width());
    painter.image(texture.id(), Rect::from_center_size(room.center(), vec2(wide, high)), WHOLE, Color32::WHITE);
}

/// In three dimensions it is laid out in so many squares a side, so that it leans like the
/// ground, and lies so many metres above that.
const SQUARES: u8 = 32;
const ABOVE_GROUND: f32 = 2.0;

/// The same over the world in three dimensions, around the place that is looked at.
pub(super) fn draw_laid_on_ground(painter: &Painter, panel: &mut MapPanelState, map: &ShownMap, sight: &Sight<'_>)
{
    let Some([across, _]) = map.sides_in_metres().filter(|[across, _]| return panel.land_shown && *across > 0.0) else
    {
        return;
    };
    let Some((texture, metres)) = panel.other_lands.laid_texture(painter.ctx(), [GROUND, EDGE]) else
    {
        return;
    };
    // cast: allow a world is some ten kilometres wide
    let [wide, high] = metres.map(|metres| return (metres / across) as f32 * sight.flown.sides().x);
    let [x, y, level] = sight.camera.target;
    let corner = |column: u8, row: u8| {
        let part = pos2(f32::from(column) / f32::from(SQUARES), f32::from(row) / f32::from(SQUARES));
        return Some((sight.on_screen([x + (part.x - 0.5) * wide, y + (0.5 - part.y) * high, level + ABOVE_GROUND])?, part));
    };
    let mut mesh = Mesh::with_texture(texture.id());
    for (row, column) in (0..SQUARES).flat_map(|row| return (0..SQUARES).map(move |column| return (row, column)))
    {
        let (right, below) = (column.saturating_add(1), row.saturating_add(1));
        let corners = [corner(column, row), corner(right, row), corner(right, below), corner(column, below)];
        if let [Some(one), Some(two), Some(three), Some(four)] = corners
        {
            let first = u32::try_from(mesh.vertices.len()).unwrap_or(u32::MAX);
            for (pos, uv) in [one, two, three, four]
            {
                mesh.vertices.push(eframe::egui::epaint::Vertex { pos, uv, color: Color32::WHITE });
            }
            let number = |more: u32| return first.saturating_add(more);
            mesh.add_triangle(number(0), number(1), number(2));
            mesh.add_triangle(number(0), number(2), number(3));
        }
    }
    painter.add(mesh);
}

/// What lies there, for the line at the top of the map.
pub(super) fn laid_in_words(panel: &MapPanelState) -> Option<String>
{
    let (game, land, place) = panel.other_lands.laid_land().filter(|_| return panel.land_shown)?;
    let land = land.of(place);
    let name = if land.name.is_empty() { game.to_string() } else { format!("{} of {game}", land.name) };
    return Some(format!("{name}, {}, at the same scale. Move the map to lay it over another place.", surface_in_words(land.size)));
}
