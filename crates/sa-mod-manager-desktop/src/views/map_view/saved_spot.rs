//! Small pieces of the map, each around the place where a save of a list was made.

use eframe::egui::{self, Color32, CornerRadius, Rect, Stroke, StrokeKind, pos2, vec2};
use super::canvas::{PLAYER_COLOR, begin_tiles, paint_tiles, player_text};
use super::open_sea::draw_open_sea;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapLook, MapTextures, ShownMap};
use crate::capabilities::world_map::PlayerPlace;

/// The part of the whole map, from left to right, that one picture shows: enough to know
/// the coast and the streets of a district again.
const PART: f32 = 0.15;

/// The dot of the player, smaller than on the map itself.
const DOT: f32 = 5.0;
const DOT_EDGE: f32 = 2.0;

/// What the pictures of one frame are drawn with.
pub(in super::super) struct SpotPictures<'a>
{
    map: Option<&'a ShownMap>,
    textures: &'a mut MapTextures,
    look: MapLook,
}

impl<'a> SpotPictures<'a>
{
    /// Before the first picture of a frame. Without a map, which may still be read, they are
    /// drawn as empty ground.
    pub(in super::super) fn begin(ui: &egui::Ui, is_dimmed: bool, map: Option<&'a ShownMap>, textures: &'a mut MapTextures) -> Self
    {
        let look = MapLook::of(is_dimmed, ui.visuals().dark_mode);
        if let Some(picture) = map.and_then(|map| return map.picture.as_ref())
        {
            begin_tiles(ui.ctx(), textures, picture, look);
        }
        return Self { map, textures, look };
    }

    /// The land around the spot with the player on it, in an area that lies on `ground`.
    /// Returns whether there was anything to draw.
    pub(in super::super) fn draw(&mut self, ui: &egui::Ui, area: Rect, spot: Option<&PlayerPlace>, ground: Color32) -> bool
    {
        let colors = colors(ui);
        let corner = CornerRadius::same(theme::CONTROL_CORNER);
        let placed = spot.zip(self.map).and_then(|(spot, map)| {
            return Some((map.picture.as_ref()?, part_around(map.place_of(spot.world)?, map.picture_size()?, area)));
        });
        let Some((picture, placed)) = placed else
        {
            ui.painter().rect(area, corner, colors.sunken, Stroke::new(1.0_f32, colors.line), StrokeKind::Inside);
            return false;
        };
        let painter = ui.painter_at(area);
        draw_open_sea(&painter, picture, self.look, placed, colors.sunken);
        paint_tiles(&painter, self.textures, picture, placed);
        let point = area.center();
        painter.circle_filled(pos2(point.x, point.y + 1.0), DOT + DOT_EDGE + 2.0, Color32::from_black_alpha(90));
        painter.circle_filled(point, DOT + DOT_EDGE, Color32::WHITE);
        painter.circle_filled(point, DOT, PLAYER_COLOR);
        // The tiles end square; what lies around the picture covers their corners.
        ui.painter().rect_stroke(area, corner, Stroke::new(4.0_f32, ground), StrokeKind::Outside);
        ui.painter().rect_stroke(area, corner, Stroke::new(1.0_f32, colors.line), StrokeKind::Inside);
        return true;
    }
}

/// Where the whole map lies when `at`, given as 0 to 1 on both axes, is in the middle of
/// the area.
fn part_around(at: egui::Pos2, picture: egui::Vec2, area: Rect) -> Rect
{
    let width = area.width() / PART;
    let height = width * picture.y / picture.x.max(1.0);
    let middle = area.center();
    return Rect::from_min_size(pos2(middle.x - at.x * width, middle.y - at.y * height), vec2(width, height));
}

/// Where a save was made, in words.
pub(in super::super) fn told_spot(spot: &PlayerPlace) -> String
{
    return player_text(spot);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_place_of_the_save_is_in_the_middle_of_its_picture()
    {
        let area = Rect::from_min_size(pos2(10.0, 20.0), vec2(150.0, 90.0));
        let placed = part_around(pos2(0.25, 0.75), vec2(2000.0, 1000.0), area);
        assert!(placed.lerp_inside(vec2(0.25, 0.75)).distance(area.center()) < 0.01);
        assert!((placed.width() * PART - area.width()).abs() < 0.01);
        assert!((placed.width() / placed.height() - 2.0).abs() < 0.001, "the land keeps its shape");
    }
}
