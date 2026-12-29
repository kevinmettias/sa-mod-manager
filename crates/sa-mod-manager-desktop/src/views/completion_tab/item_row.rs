//! A line of a card beside the checklist: the tile of an item or of a category,
//! its name with a second line below it, and a figure at the end.

use eframe::egui::{self, Color32, CornerRadius, Rect, Vec2, collapsing_header::CollapsingState, pos2, vec2};
use super::{ChecklistAction, look_of};
use super::group_cards::{GroupSign, paint_sign};
use super::sections::When;
use super::super::cards::paint_fold_mark;
use super::super::compact_text::{Piece, fits_in, is_named_after, line_of_pieces, with_its_end};
use super::super::fact_table::{fact_table, row, value};
use super::super::hint::{hint_below, title_of_card};
use super::super::hints;
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, MarkerKey};
use crate::capabilities::progress::{ItemStanding, NextGain};

const ROW_HEIGHT: f32 = 44.0;
pub(super) const TILE_SIDE: f32 = 28.0;

/// The same of a row that has no second line.
const LOW_ROW_HEIGHT: f32 = 30.0;
const LOW_TILE_SIDE: f32 = 22.0;

const AFTER_TILE: f32 = 11.0;

/// What the mark of a row that folds open takes at its end.
const FOLD_ROOM: f32 = 18.0;

pub(super) struct ItemRow<'a>
{
    /// None for a category that the checklist does not have.
    pub(super) sign: Option<GroupSign<'a>>,
    pub(super) name: &'a str,
    /// Who gives it.
    pub(super) person: Option<&'a str>,
    /// The second line, what matters most first. What does not fit is left out.
    /// Without any the row is a lower one.
    pub(super) below: Vec<Piece>,
    pub(super) end: String,
    pub(super) end_color: Color32,
    /// For a row that folds open: whether it is.
    pub(super) is_open: Option<bool>,
}

/// The font of the second line.
pub(super) fn small_font() -> egui::FontId
{
    return egui::FontId::proportional(theme::SMALL_SIZE);
}

/// The tile of a category with the icon of one of its items, and whether that can
/// be done.
pub(super) fn sign_of_item<'c>(checklist: &'c Checklist, category_id: &str, id: &str, when: When) -> Option<GroupSign<'c>>
{
    let index = checklist.data.progress.categories.iter().position(|category| return category.id == category_id)?;
    let look = look_of(checklist, index, category_id).with_icon(checklist.icon_of_item(category_id, id));
    return Some(GroupSign::Category(look, when));
}

/// What a click on the row of an item asks for, and what the pointer on it does:
/// its place on the map, when it has one there.
pub(super) fn place_asked(row: &egui::Response, checklist: &Checklist, category_id: &str, id: &str) -> Option<ChecklistAction>
{
    if !checklist.mapped.contains(category_id)
    {
        return None;
    }
    let (category, item) = (category_id.to_string(), id.to_string());
    if row.clicked()
    {
        return Some(ChecklistAction::ShowOnMap { category, item });
    }
    return row.hovered().then(|| return ChecklistAction::Point(MarkerKey { category, item }));
}

/// The hint of a row, which leads to the map: the whole name of the item, what is known
/// of it, and what a click does.
pub(super) fn about_item(ui: &mut egui::Ui, name: &str, standing: Option<&ItemStanding>, worth: Option<&NextGain>)
{
    title_of_card(ui, name);
    facts_of_item(ui, standing, worth);
    hint_below(ui, &hints::completion::ITEM_ON_MAP);
}

/// When an item can be done, what it needs, and what it is worth in the game's own percentage.
pub(super) fn facts_of_item(ui: &mut egui::Ui, standing: Option<&ItemStanding>, worth: Option<&NextGain>)
{
    if let Some(standing) = standing.filter(|standing| return standing.says_more())
    {
        fact_table(ui, standing, |_| return false);
    }
    if let Some(worth) = worth
    {
        row(ui, "Worth", |ui| value(ui, &worth.of_one_in_words(), colors(ui).text));
    }
}

impl ItemRow<'_>
{
    /// Draw it as a row that opens to `inside`, which stands below its words.
    pub(super) fn show_fold(mut self, ui: &mut egui::Ui, key: impl std::hash::Hash, inside: impl FnOnce(&mut egui::Ui)) -> egui::Response
    {
        let id = ui.make_persistent_id(key);
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, false);
        self.is_open = Some(state.is_open());
        let row = self.show(ui);
        if row.clicked()
        {
            state.toggle(ui);
        }
        state.show_body_unindented(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(TILE_SIDE + AFTER_TILE);
                ui.vertical(inside);
            });
        });
        return row;
    }

    pub(super) fn show(&self, ui: &mut egui::Ui) -> egui::Response
    {
        let kind = if self.is_open.is_some() { egui::WidgetType::CollapsingHeader } else { egui::WidgetType::Button };
        return self.drawn(ui, egui::Sense::click(), kind).on_hover_cursor(egui::CursorIcon::PointingHand);
    }

    /// Draw it as a row that only tells: a click on it does nothing.
    pub(super) fn show_still(&self, ui: &mut egui::Ui) -> egui::Response
    {
        return self.drawn(ui, egui::Sense::hover(), egui::WidgetType::Label);
    }

    fn drawn(&self, ui: &mut egui::Ui, sense: egui::Sense, kind: egui::WidgetType) -> egui::Response
    {
        let height = if self.below.is_empty() { LOW_ROW_HEIGHT } else { ROW_HEIGHT };
        let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), sense);
        response.widget_info(|| return egui::WidgetInfo::labeled(kind, true, self.name));
        if ui.is_rect_visible(row)
        {
            self.paint(ui, row, &response);
        }
        return response;
    }

    fn paint(&self, ui: &egui::Ui, row: Rect, response: &egui::Response)
    {
        let colors = colors(ui);
        // The rows reach a little beyond the words above them, so that the words stand in one line.
        let plate = row.expand2(vec2(6.0, 0.0));
        let near = ui.ctx().animate_bool(response.id, response.hovered() || response.has_focus());
        ui.painter().rect_filled(plate, CornerRadius::same(theme::CONTROL_CORNER), colors.hovered.gamma_multiply(near));

        let is_low = self.below.is_empty();
        let side = if is_low { LOW_TILE_SIDE } else { TILE_SIDE };
        let tile = Rect::from_center_size(pos2(row.left() + side / 2.0, row.center().y), Vec2::splat(side));
        if let Some(sign) = &self.sign
        {
            paint_sign(ui, tile, sign);
        }
        let mut right = row.right();
        if let Some(is_open) = self.is_open
        {
            let openness = ui.ctx().animate_bool(response.id.with("open"), is_open);
            paint_fold_mark(ui.painter(), pos2(right - 6.0, row.center().y), openness, colors.muted);
            right -= FOLD_ROOM;
        }

        let end = ui.painter().layout_no_wrap(self.end.clone(), theme::strong_font(ui.style(), theme::SMALL_SIZE), self.end_color);
        let (left, name_end) = (tile.right() + AFTER_TILE, right - end.size().x);
        let name = self.name_line(ui, name_end - 10.0 - left);
        // The figure of a row that folds stands beside both lines, any other beside the name.
        let below_end = if self.is_open.is_some() { name_end - 10.0 } else { right };
        let below = ui.fonts(|fonts| {
            let line = line_of_pieces(fonts, below_end - left, 9.0, &self.below);
            return fonts.layout_job(line);
        });

        let painter = ui.painter();
        if is_low
        {
            painter.galley(pos2(left, row.center().y - name.size().y / 2.0), name, colors.text);
            painter.galley(pos2(name_end, row.center().y - end.size().y / 2.0), end, self.end_color);
            return;
        }
        painter.galley(pos2(left, row.center().y - 1.0 - name.size().y), name, colors.text);
        painter.galley(pos2(left, row.center().y + 1.0), below, colors.muted);
        let end_top = if self.is_open.is_some() { row.center().y - end.size().y / 2.0 } else { row.center().y - 3.0 - end.size().y };
        painter.galley(pos2(name_end, end_top), end, self.end_color);
    }

    /// The name, and after it who gives the item where the whole of that fits: the first
    /// letter of a person tells nobody anything.
    fn name_line(&self, ui: &egui::Ui, room: f32) -> std::sync::Arc<egui::Galley>
    {
        let colors = colors(ui);
        let font = egui::TextStyle::Body.resolve(ui.style());
        let words = ui.fonts(|fonts| return with_its_end(self.name, fits_in(fonts, &font, room)));
        let line = |person: Option<&str>| {
            let mut line = egui::text::LayoutJob::default();
            // The person is only named where there is room for the whole line.
            if person.is_none()
            {
                line.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
            }
            line.append(&words, 0.0, egui::TextFormat::simple(font.clone(), colors.text));
            if let Some(person) = person
            {
                line.append(person, 8.0, egui::TextFormat::simple(small_font(), colors.muted));
            }
            return ui.fonts(|fonts| return fonts.layout_job(line));
        };
        // An item that is named after the person says it once.
        let person = self.person.filter(|person| return !is_named_after(self.name, person));
        let whole = line(person);
        return if person.is_none() || whole.size().x <= room { whole } else { line(None) };
    }
}
