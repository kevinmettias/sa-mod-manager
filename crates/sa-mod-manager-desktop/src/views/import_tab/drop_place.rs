//! The place that packages are dropped on, with the two ways to choose them instead.

use eframe::egui::{self, Align, Align2, CornerRadius, FontId, Layout, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};
use super::ImportAsk;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, arc, labeled_button};
use super::super::mod_tile::cut;
use crate::theme::{self, colors};

/// With nothing on the page yet it is the first thing to see; later it is one line.
const TALL: f32 = 208.0;
const LOW: f32 = 74.0;

/// The round plate behind the mark.
const PLATE: f32 = 58.0;
const LOW_PLATE: f32 = 40.0;

/// The room of the two buttons, and their height.
const BUTTONS: f32 = 238.0;
const BUTTON_ROW: f32 = 32.0;

/// From this room on the line has all of its words.
const WITH_ALL_WORDS: f32 = 340.0;

/// The dashes of the border.
const DASH: f32 = 7.0;
const DASH_GAP: f32 = 5.0;
const CORNER: f32 = 12.0;

const TITLE: &str = "Drop your mods here";
const HELD: &str = "Let go to look at them";
const KINDS: &str = "zip, 7z, rar, wrap or a folder, as many as you like at once";
const KINDS_ALONE: &str = "zip, 7z, rar, wrap or a folder";

pub(super) fn drop_place(ui: &mut egui::Ui, is_empty: bool, asks: &mut Vec<ImportAsk>)
{
    let height = if is_empty { TALL } else { LOW };
    let (area, place) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    place.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, TITLE));
    let is_held = ui.input(|input| return !input.raw.hovered_files.is_empty());
    let openness = ui.ctx().animate_bool_responsive(place.id, is_held);
    let colors = colors(ui);
    let is_near = place.hovered() || place.has_focus();
    let fill = theme::mixed(colors.sunken, colors.accent, 0.03 + 0.12 * openness + if is_near { 0.03 } else { 0.0 });
    let edge = theme::mixed(colors.faint, colors.accent, if is_near { 0.7 } else { openness.max(0.15) });
    let painter = ui.painter();
    painter.rect_filled(area, CornerRadius::same(theme::CARD_CORNER), fill);
    painter.extend(Shape::dashed_line(&rounded(area.shrink(1.0)), Stroke::new(1.5_f32, edge), DASH, DASH_GAP));
    let text = if is_held { HELD } else { TITLE };
    let title = |size: f32| return (theme::strong_font(ui.style(), size), colors.text);
    let small = FontId::proportional(theme::SMALL_SIZE);
    let buttons = if is_empty
    {
        let middle = pos2(area.center().x, area.top() + 22.0 + PLATE / 2.0);
        // The mark sinks a little while something is held over it.
        paint_mark(ui, pos2(middle.x, middle.y + 3.0 * openness), PLATE);
        let (font, ink) = title(theme::TITLE_SIZE);
        painter.text(pos2(middle.x, area.top() + 102.0), Align2::CENTER_CENTER, text, font, ink);
        painter.text(pos2(middle.x, area.top() + 125.0), Align2::CENTER_CENTER, KINDS, small, colors.muted);
        Rect::from_center_size(pos2(middle.x, area.bottom() - 40.0), vec2(BUTTONS.min(area.width()), BUTTON_ROW))
    }
    else
    {
        let middle = pos2(area.left() + 18.0 + LOW_PLATE / 2.0, area.center().y);
        paint_mark(ui, middle, LOW_PLATE);
        let (font, ink) = title(theme::BODY_SIZE);
        let left = middle.x + LOW_PLATE / 2.0 + 12.0;
        let buttons = Rect::from_min_max(pos2(area.right() - 14.0 - BUTTONS, area.top()), pos2(area.right() - 14.0, area.bottom()));
        let room = buttons.left() - left - 8.0;
        let (upper, lower) = (cut(ui, text, font, ink, room), cut(ui, if room < WITH_ALL_WORDS { KINDS_ALONE } else { KINDS }, small, colors.muted, room));
        painter.galley(pos2(left, middle.y - upper.size().y), upper, ink);
        painter.galley(pos2(left, middle.y + 1.0), lower, colors.muted);
        buttons
    };
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(buttons).layout(Layout::right_to_left(Align::Center)));
    row.spacing_mut().item_spacing.x = 8.0;
    if labeled_button(&mut row, Icon::Folder, "A folder\u{2026}", Weight::Plain).explained(&hints::import::CHOOSE_FOLDER).clicked()
    {
        asks.push(ImportAsk::ChooseFolder);
    }
    let weight = if is_empty { Weight::Main } else { Weight::Plain };
    if labeled_button(&mut row, Icon::File, "Choose files\u{2026}", weight).explained(&hints::import::CHOOSE_FILES).clicked()
        || place.on_hover_cursor(egui::CursorIcon::PointingHand).explained(&hints::import::DROP).clicked()
    {
        asks.push(ImportAsk::ChooseFiles);
    }
}

fn paint_mark(ui: &egui::Ui, middle: Pos2, side: f32)
{
    let accent = colors(ui).accent;
    ui.painter().circle_filled(middle, side / 2.0, accent.gamma_multiply(0.16));
    Icon::Import.paint(ui.painter(), middle, side * 0.46, theme::ink(ui, accent));
}

/// The line around an area with round corners, closed.
fn rounded(area: Rect) -> Vec<Pos2>
{
    let inner = area.shrink(CORNER);
    let corners = [(inner.right_bottom(), 0.0), (inner.left_bottom(), 0.25), (inner.left_top(), 0.5), (inner.right_top(), 0.75)];
    let mut line: Vec<Pos2> = corners.into_iter().flat_map(|(middle, from)| return arc(middle, CORNER, from, from + 0.25)).collect();
    line.extend(line.first().copied());
    return line;
}
