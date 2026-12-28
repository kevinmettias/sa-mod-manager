//! The map page while the save and the map of the game are read: the list with its
//! search, its filters and its categories, and beside it the ground of the map.

use eframe::egui::{self, Rect, pos2, vec2};
use super::super::page_outline::PageOutline;
use super::super::super::theme;

/// The name that the outline of this page is kept by.
pub(super) const PAGE: &str = "map";

/// What the ground of a map says until the map is there.
pub(super) const READING: &str = "Reading the map of the game";

/// How far a name and its bar reach in each line, as parts of the room. They repeat.
const NAMES: [f32; 7] = [0.44, 0.5, 0.36, 0.48, 0.3, 0.42, 0.55];
const LINE_HEIGHT: f32 = 42.0;
const TILE_SIDE: f32 = 24.0;

/// The list beside the map.
pub(super) fn list_outline(ui: &mut egui::Ui)
{
    let outline = PageOutline::begin(ui, PAGE);
    let (room, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    let mut top = room.top();
    let mut row = |height: f32, gap: f32, widths: &[f32]| {
        let mut left = room.left();
        for width in widths
        {
            let width = (room.width() * width).min(room.right() - left);
            outline.block(Rect::from_min_size(pos2(left, top), vec2(width, height)), theme::CONTROL_CORNER);
            left += width + 8.0;
        }
        top += height + gap;
    };
    row(30.0, 7.0, &[1.0]);
    row(28.0, 7.0, &[0.25, 0.31, 0.34]);
    row(26.0, 22.0, &[0.48, 0.5]);
    row(28.0, 16.0, &[0.28, 0.26, 0.16]);
    let lines = names_down(Rect::from_min_max(pos2(room.left(), top), room.max));
    for (area, name) in lines
    {
        let tile = Rect::from_min_size(pos2(area.left() + 8.0, area.top() + 6.0), egui::Vec2::splat(TILE_SIDE));
        outline.block(tile, 6);
        let left = tile.right() + 10.0;
        let width = area.right() - 16.0 - left;
        outline.words(pos2(left, area.top() + 13.0), width * name, theme::BODY_SIZE);
        outline.words(pos2(left + width - 34.0, area.top() + 13.0), 34.0, theme::SMALL_SIZE);
        outline.block(Rect::from_min_size(pos2(left, area.top() + 26.0), vec2(width, 4.0)), 2);
    }
}

/// The lines that fit into a room, each with how long its name is.
fn names_down(room: Rect) -> impl Iterator<Item = (Rect, f32)>
{
    // cast: allow a few dozen lines
    let count = (room.height() / LINE_HEIGHT).floor().max(0.0) as u16;
    return (0..count).zip(NAMES.into_iter().cycle()).map(move |(line, name)| {
        let top = room.top() + f32::from(line) * LINE_HEIGHT;
        return (Rect::from_min_size(pos2(room.left(), top), vec2(room.width(), LINE_HEIGHT)), name);
    });
}

/// The ground of the map.
pub(super) fn ground_outline(ui: &mut egui::Ui)
{
    let outline = PageOutline::begin(ui, PAGE);
    let (canvas, response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    outline.ground(canvas, 0);
    outline.told(canvas.center(), READING);
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, READING));
}
