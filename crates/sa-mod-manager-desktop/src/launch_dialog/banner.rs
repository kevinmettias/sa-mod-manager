//! What every launch window begins with: the wide picture of the game with its name on it.
//! It turns into the ground of the window towards its lower edge.

use std::path::PathBuf;
use eframe::egui::{self, Align2, Color32, CornerRadius, Rect, Vec2, pos2, vec2};
use crate::theme::{self, Colors};
use crate::views::paint_program_mark;
use crate::window::{ArtShelf, paint_fade};

/// From the edge of the window to what stands in it.
pub(super) const EDGE: f32 = 22.0;

const MARK_SIDE: f32 = 40.0;
const NAME_WIDTH: f32 = 210.0;

/// So long the pictures take to show, once they were read.
const APPEARING: f32 = 0.18;

pub(super) struct Banner
{
    game_name: String,
    game_root: Option<PathBuf>,
    shelf: ArtShelf,
}

impl Banner
{
    pub(super) fn of(game_name: String, game_root: Option<PathBuf>) -> Self
    {
        return Self { game_name, game_root, shelf: ArtShelf::default() };
    }

    /// Draw it over the whole width of the window.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, height: f32)
    {
        let colors = theme::colors(ui);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
        let art = self.game_root.as_ref().and_then(|root| return self.shelf.follow(ui.ctx(), root));
        let strength = ui.ctx().animate_bool_with_time(ui.id().with("art"), art.is_some(), APPEARING);
        let painter = ui.painter();
        painter.rect_filled(area, CornerRadius::ZERO, colors.surface);
        let has_picture = art.as_ref().is_some_and(|art| return art.paint_wide(painter, area, CornerRadius::ZERO, strength));
        if has_picture
        {
            // The name is white in most games, and some pictures are as good as white.
            let shade = Color32::from_black_alpha(150).gamma_multiply(strength);
            let left = Rect::from_min_max(area.min, pos2(area.left() + area.width() * 0.62, area.bottom()));
            paint_fade(painter, left, [shade, Color32::TRANSPARENT], false);
        }
        let low = Rect::from_min_max(pos2(area.left(), area.bottom() - height * 0.42), area.max);
        paint_fade(painter, low, [colors.window.gamma_multiply(0.0), colors.window], true);
        let place = Rect::from_min_max(pos2(area.left() + EDGE, area.top() + 18.0), pos2(area.left() + EDGE + NAME_WIDTH, area.bottom() - 16.0));
        let has_name = art.as_ref().is_some_and(|art| return art.paint_name(painter, place, strength));
        if !has_name && (art.is_some() || self.game_root.is_none())
        {
            self.write_name(ui, place, if has_picture { Color32::WHITE } else { colors.text }, colors);
        }
    }

    /// The name in the letters of the program, where there is no picture of it.
    fn write_name(&self, ui: &egui::Ui, place: Rect, ink: Color32, colors: &Colors)
    {
        let mark = Rect::from_min_size(pos2(place.left(), place.bottom() - MARK_SIDE - 6.0), Vec2::splat(MARK_SIDE));
        paint_program_mark(ui.painter(), mark, colors);
        let at = pos2(mark.right() + 14.0, mark.center().y);
        ui.painter().text(at, Align2::LEFT_CENTER, &self.game_name, theme::strong_font(ui.style(), theme::TITLE_SIZE + 2.0), ink);
    }
}
