//! The land of another game over the open map, at the same scale. It stays in the middle of
//! what is seen, so moving the map lays it over another place.

use eframe::egui::{Color32, Painter, Pos2, Rect, vec2};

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

/// What lies there, for the line at the top of the map.
pub(super) fn laid_in_words(panel: &MapPanelState) -> Option<String>
{
    let (game, land, place) = panel.other_lands.laid_land().filter(|_| return panel.land_shown)?;
    let land = land.of(place);
    let name = if land.name.is_empty() { game.to_string() } else { format!("{} of {game}", land.name) };
    return Some(format!("{name}, {}, at the same scale. Move the map to lay it over another place.", surface_in_words(land.size)));
}
