//! One mod in the order: its switch, its place, its picture and name, and what
//! is to be known about it. The whole row can be dragged to another place.

use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Layout, Pos2, Rect, Stroke, pos2, vec2};
use super::super::hint::{Explained, Hint, Said};
use super::super::hints;
use super::super::page_parts::text_field;
use super::super::icons::{ICON_BUTTON_SIDE, ICON_SIDE, Icon};
use super::super::drag_reorder::CarriedMod;
use super::flags::FlagSources;
use super::super::mod_tile::{cut, paint_mod_tile};
use super::super::mod_words::about_mod;
use super::super::switch::switch;
use super::{EffectiveDisplay, ProfileModEntry};
use crate::theme::{self, colors};

pub(super) const ROW_HEIGHT: f32 = 54.0;
pub(super) const ROW_GAP: f32 = 4.0;

/// Where the parts of a row begin, from its left edge.
const SWITCH_AT: f32 = 26.0;
const RANK_AT: f32 = 66.0;
const PICTURE_AT: f32 = 108.0;
const NAME_AT: f32 = 156.0;

/// A row narrower than this has no picture, and one narrower than this no number: the
/// name is what a mod is known by.
const LEAST_FOR_PICTURE: f32 = 330.0;
const LEAST_FOR_RANK: f32 = 270.0;

const SWITCH_ROOM: f32 = 40.0;
const RANK_ROOM: f32 = 38.0;
const PICTURE_SIDE: f32 = 38.0;

/// A row narrower than this does not name the kinds of content.
const LEAST_FOR_KINDS: f32 = 560.0;

/// The part of a row's room its signs may take from the name.
const SIGNS_SHARE: f32 = 0.42;

/// How long a row takes to glide to its new place, in seconds.
const GLIDE: f32 = 0.18;

/// How much of a row is left to be seen while it is carried, and of a mod's
/// picture while it is off.
const CARRIED: f32 = 0.35;
const OFF: f32 = 0.45;

/// What was asked of a mod in its row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RowAsk
{
    Enable(bool),
    /// To this place in the order, counted from 0.
    MoveTo(usize),
    Details,
    Files,
    Conflicts,
    Remove,
}

pub(super) struct ModRow<'a>
{
    pub(super) entry: &'a ProfileModEntry,
    pub(super) display: &'a EffectiveDisplay,
    pub(super) picture: Option<egui::TextureId>,
    /// The colour the user gave the mod.
    pub(super) label: Option<Color32>,
    pub(super) has_note: bool,
    pub(super) flags: FlagSources<'a>,
    /// The mod's place in the whole order, counted from 0.
    pub(super) rank: usize,
    pub(super) count: usize,
    /// The order can be changed: no filter leaves mods out.
    pub(super) can_move: bool,
}

/// What a row has room for before the name, and where the name begins.
#[derive(Debug, PartialEq)]
struct BeforeName
{
    has_rank: bool,
    has_picture: bool,
    name_at: f32,
}

impl BeforeName
{
    fn of(width: f32) -> Self
    {
        let (has_rank, has_picture) = (width >= LEAST_FOR_RANK, width >= LEAST_FOR_PICTURE);
        let name_at = match (has_rank, has_picture)
        {
            (_, true) => NAME_AT,
            (true, false) => PICTURE_AT,
            (false, false) => RANK_AT + 6.0,
        };
        return Self { has_rank, has_picture, name_at };
    }

    /// Where the switch and the number end, from the left edge.
    fn parts_end(&self) -> f32
    {
        return if self.has_rank { RANK_AT + RANK_ROOM } else { SWITCH_AT + SWITCH_ROOM };
    }
}

/// What of a row a test or the keyboard finds again.
pub(super) fn row_id(mod_id: &str) -> egui::Id
{
    return egui::Id::new(("mod_row", mod_id));
}

pub(super) fn move_up_id(mod_id: &str) -> egui::Id
{
    return egui::Id::new(("mod_up", mod_id));
}

pub(super) fn rank_id(mod_id: &str) -> egui::Id
{
    return egui::Id::new(("mod_rank", mod_id));
}

impl ModRow<'_>
{
    /// Draw the row where the list goes on. `list_top` is where the list
    /// starts, so scrolling is not taken for a move.
    pub(super) fn show(&self, ui: &mut egui::Ui, list_top: f32) -> (egui::Response, Option<RowAsk>)
    {
        let size = vec2(ui.available_width(), ROW_HEIGHT);
        let (place, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let sense = if self.can_move { egui::Sense::click_and_drag() } else { egui::Sense::click() };
        let response = ui.interact(place, row_id(&self.entry.id), sense);
        if self.can_move
        {
            response.dnd_set_drag_payload(CarriedMod(self.rank));
        }
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Other, true, &self.display.title));
        let area = self.glided(ui, place, list_top);
        if !ui.is_rect_visible(area)
        {
            return (response, None);
        }
        let mut ask = None;
        let is_near = response.contains_pointer() && !egui::DragAndDrop::has_any_payload(ui.ctx());
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let ui = &mut ui;
        if response.dragged()
        {
            ui.multiply_opacity(CARRIED);
        }
        self.paint_ground(ui, area, is_near, response.has_focus());
        let grip = if self.can_move && is_near { colors(ui).muted } else { colors(ui).line };
        Icon::Grip.paint(ui.painter(), pos2(area.left() + 14.0, area.center().y), ICON_SIDE, grip);

        let cell = |from: f32, width: f32| return Rect::from_min_size(pos2(area.left() + from, area.top()), vec2(width, area.height()));
        let id = egui::Id::new(("mod_switch", &self.entry.id));
        let now = if self.entry.enabled { "On: the next start takes this mod in" } else { "Off: the next start leaves this mod out" };
        if switch(ui, cell(SWITCH_AT, SWITCH_ROOM), id, self.entry.enabled, "Mod is on").explained(hints::mods::SWITCH.now(now)).clicked()
        {
            ask = Some(RowAsk::Enable(!self.entry.enabled));
        }
        let before = BeforeName::of(area.width());
        if before.has_rank
        {
            ask = self.rank_cell(ui, cell(RANK_AT, RANK_ROOM), is_near).or(ask);
        }
        if before.has_picture
        {
            self.paint_picture(ui, pos2(area.left() + PICTURE_AT + PICTURE_SIDE / 2.0, area.center().y));
        }
        let (signs_from, menu_ask) = self.signs(ui, area, is_near);
        ask = menu_ask.or(ask);
        self.paint_name(ui, Rect::from_min_max(pos2(area.left() + before.name_at, area.top()), pos2(signs_from - 10.0, area.bottom())));

        response.context_menu(|ui| ask = self.menu(ui).or(ask.take()));
        if response.double_clicked()
        {
            ask = Some(RowAsk::Details);
        }
        ask = ask.or_else(|| return self.keys(ui, &response));
        let own_parts = [
            Rect::from_min_max(pos2(area.left() + SWITCH_AT, area.top()), pos2(area.left() + before.parts_end(), area.bottom())),
            Rect::from_min_max(pos2(signs_from, area.top()), area.max),
        ];
        return (self.with_hint(response, own_parts), ask);
    }

    /// Tell what the row is, and at its left end that it can be taken there. Its switch,
    /// its number and its signs lie on it and speak for themselves, and where the pointer
    /// is on `own_parts`, the row is silent: two hints at once would hide each other.
    fn with_hint(&self, row: egui::Response, own_parts: [Rect; 2]) -> egui::Response
    {
        let pointer = row.hover_pos();
        if pointer.is_some_and(|pointer| return own_parts.iter().any(|part| return part.contains(pointer)))
        {
            return row;
        }
        let place = format!("Place {} of {}", self.rank.saturating_add(1), self.count);
        if pointer.is_some_and(|pointer| return pointer.x < row.rect.left() + SWITCH_AT)
        {
            return row.explained(hints::mods::GRIP.now(place).refused(self.why_not_moved()));
        }
        let state = if self.entry.enabled { "on" } else { "off" };
        return row.explained(hints::mods::ROW.named(&self.display.title).now(format!("{place}, {state}")));
    }

    /// Why the order cannot be changed at the moment; empty where it can.
    fn why_not_moved(&self) -> &'static str
    {
        return if self.can_move { "" } else { "Only some of the mods are shown. Show all mods to change the order" };
    }

    /// Where the row is on the way to its place in the list.
    fn glided(&self, ui: &egui::Ui, place: Rect, list_top: f32) -> Rect
    {
        let height = place.top() - list_top;
        let id = egui::Id::new(("mod_row_height", &self.entry.id));
        let time = if ui.style().animation_time > 0.0 { GLIDE } else { 0.0 };
        let shown = ui.ctx().animate_value_with_time(id, height, time);
        return place.translate(vec2(0.0, shown - height));
    }

    fn paint_ground(&self, ui: &egui::Ui, area: Rect, is_near: bool, is_focused: bool)
    {
        let colors = colors(ui);
        let near = ui.ctx().animate_bool_responsive(egui::Id::new(("mod_row_near", &self.entry.id)), is_near || is_focused);
        let rest = if self.entry.enabled { colors.surface } else { colors.window };
        let edge = if is_focused { colors.accent } else { theme::mixed(colors.line, colors.faint, near * 0.6) };
        let corner = CornerRadius::same(theme::CARD_CORNER);
        ui.painter().rect(area, corner, theme::mixed(rest, colors.hovered, near * 0.7), Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
        if let Some(label) = self.label
        {
            let bar = Rect::from_min_size(pos2(area.left() + 1.0, area.top() + 12.0), vec2(3.0, area.height() - 24.0));
            ui.painter().rect_filled(bar, CornerRadius::same(2), label);
        }
    }

    /// The place in the order: a number that can be typed over, between two
    /// arrows that show up under the pointer.
    fn rank_cell(&self, ui: &mut egui::Ui, cell: Rect, is_near: bool) -> Option<RowAsk>
    {
        let number = Rect::from_center_size(cell.center(), vec2(cell.width(), 20.0));
        if !self.can_move
        {
            paint_rank(ui, number.center(), self.rank, colors(ui).muted);
            let fixed = ui.interact(number, rank_id(&self.entry.id), egui::Sense::hover());
            fixed.explained(hints::mods::RANK.now(self.rank_in_words()).refused(self.why_not_moved()));
            return None;
        }
        let typed = self.typed_rank(ui, number);
        let last = self.count.saturating_sub(1);
        let mut ask = typed;
        let above = Rect::from_min_max(pos2(cell.left(), cell.top() + 2.0), pos2(cell.right(), number.top()));
        let below = Rect::from_min_max(pos2(cell.left(), number.bottom()), pos2(cell.right(), cell.bottom() - 2.0));
        let down_id = egui::Id::new(("mod_down", &self.entry.id));
        for (area, id, icon, target, hint) in [
            (above, move_up_id(&self.entry.id), Icon::ChevronUp, self.rank.checked_sub(1), &hints::mods::MOVE_UP),
            (below, down_id, Icon::ChevronDown, (self.rank < last).then(|| return self.rank.saturating_add(1)), &hints::mods::MOVE_DOWN),
        ]
        {
            let Some(target) = target else
            {
                continue;
            };
            let arrow = ui.interact(area, id, egui::Sense::click()).explained(hint);
            arrow.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, hint.name));
            let color = if arrow.hovered() || arrow.has_focus() { colors(ui).accent } else { colors(ui).muted };
            if is_near || arrow.has_focus()
            {
                icon.paint(ui.painter(), area.center(), 13.0, color);
            }
            if arrow.clicked()
            {
                ask = Some(RowAsk::MoveTo(target));
            }
        }
        return ask;
    }

    fn rank_in_words(&self) -> String
    {
        return format!("Number {} of {}", self.rank.saturating_add(1), self.count);
    }

    /// The number, or the field it is typed into after a click on it.
    fn typed_rank(&self, ui: &mut egui::Ui, area: Rect) -> Option<RowAsk>
    {
        let id = rank_id(&self.entry.id);
        let field_id = id.with("field");
        let Some(mut text) = ui.data(|data| return data.get_temp::<String>(id)) else
        {
            let number = ui.interact(area, id, egui::Sense::click()).on_hover_cursor(egui::CursorIcon::Text);
            let number = number.explained(hints::mods::RANK.now(self.rank_in_words()));
            number.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Place in the order"));
            let color = if number.hovered() { colors(ui).text } else { colors(ui).muted };
            paint_rank(ui, area.center(), self.rank, color);
            if number.clicked()
            {
                ui.data_mut(|data| data.insert_temp(id, self.rank.saturating_add(1).to_string()));
                ui.memory_mut(|memory| memory.request_focus(field_id));
            }
            return None;
        };
        let field = text_field(&mut text).id(field_id).horizontal_align(Align::Center).margin(vec2(2.0, 1.0));
        let field = ui.put(area, field).explained(&hints::mods::RANK_TYPED);
        let is_entered = field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter));
        if field.lost_focus()
        {
            ui.data_mut(|data| data.remove::<String>(id));
        }
        else
        {
            ui.data_mut(|data| data.insert_temp(id, text.clone()));
        }
        let target = text.trim().parse::<usize>().ok().filter(|_| return is_entered)?;
        let target = target.clamp(1, self.count.max(1)).saturating_sub(1);
        return (target != self.rank).then_some(RowAsk::MoveTo(target));
    }

    /// The mod's own picture, or a tile with its first letter.
    fn paint_picture(&self, ui: &egui::Ui, middle: Pos2)
    {
        let tile = Rect::from_center_size(middle, egui::Vec2::splat(PICTURE_SIDE));
        let shown = if self.entry.enabled { 1.0 } else { OFF };
        paint_mod_tile(ui, tile, [self.entry.id.as_str(), self.display.title.as_str()], self.picture, shown);
    }

    /// The signs and the menu at the right end. Returns where they begin.
    fn signs(&self, ui: &mut egui::Ui, area: Rect, is_near: bool) -> (f32, Option<RowAsk>)
    {
        let room = area.width() - NAME_AT;
        let from = area.right() - 8.0 - (room * SIGNS_SHARE).max(ICON_BUTTON_SIDE);
        let place = Rect::from_min_max(pos2(from, area.top()), pos2(area.right() - 8.0, area.bottom()));
        let builder = egui::UiBuilder::new().max_rect(place).layout(Layout::right_to_left(Align::Center)).id_salt(("mod_signs", &self.entry.id));
        let mut side = ui.new_child(builder);
        side.set_clip_rect(place.intersect(ui.clip_rect()));
        side.spacing_mut().item_spacing.x = 5.0;
        let mut ask = None;
        let button = egui::Button::new("").frame(false).min_size(egui::Vec2::splat(ICON_BUTTON_SIDE));
        let menu = egui::menu::menu_custom_button(&mut side, button, |ui| ask = self.menu(ui)).response;
        let ink = match (menu.hovered() || menu.has_focus(), is_near)
        {
            (true, _) => colors(ui).text,
            (false, true) => colors(ui).muted,
            (false, false) => colors(ui).faint,
        };
        Icon::More.paint(ui.painter(), menu.rect.center(), ICON_SIDE, ink);
        menu.explained(&hints::mods::ROW_MENU);
        self.flags.show(&mut side, &self.entry.id);
        if area.width() >= LEAST_FOR_KINDS
        {
            side.add_space(3.0);
            self.flags.show_kinds(&mut side, &self.entry.id);
        }
        return (side.min_rect().left().max(place.left()), ask);
    }

    fn paint_name(&self, ui: &egui::Ui, room: Rect)
    {
        let colors = colors(ui);
        let (title_ink, note_ink) = if self.entry.enabled { (colors.text, colors.muted) } else { (colors.faint, colors.faint) };
        let note_room = if self.has_note { 18.0 } else { 0.0 };
        let title = cut(ui, &self.display.title, theme::strong_font(ui.style(), theme::BODY_SIZE), title_ink, room.width() - note_room);
        let about = about_mod(self.display, None);
        let painter = ui.painter();
        let title_height = title.size().y;
        let title_end = room.left() + title.size().x;
        let Some(about) = about.map(|about| return cut(ui, &about, FontId::proportional(theme::SMALL_SIZE), note_ink, room.width())) else
        {
            painter.galley(pos2(room.left(), room.center().y - title_height / 2.0), title, title_ink);
            return;
        };
        let top = room.center().y - (title_height + about.size().y + 1.0) / 2.0;
        painter.galley(pos2(room.left(), top), title, title_ink);
        painter.galley(pos2(room.left(), top + title_height + 1.0), about, note_ink);
        if self.has_note
        {
            Icon::Edit.paint(painter, pos2(title_end + 10.0, top + title_height / 2.0), 11.0, colors.accent);
        }
    }

    fn menu(&self, ui: &mut egui::Ui) -> Option<RowAsk>
    {
        let mut ask = None;
        // It is offered where nothing speaks against it.
        let mut offer = |ui: &mut egui::Ui, why_not: &str, hint: &'static Hint, own: RowAsk| {
            let entry = ui.add_enabled(why_not.is_empty(), egui::Button::new(hint.name));
            if entry.explained(Said::from(hint).refused(why_not)).clicked()
            {
                ask = Some(own);
                ui.close_menu();
            }
        };
        ui.set_min_width(210.0);
        offer(ui, "", &hints::mods::DETAILS, RowAsk::Details);
        offer(ui, "", &hints::mods::SHOW_FILES, RowAsk::Files);
        offer(ui, "", &hints::mods::SHOW_CONFLICTS, RowAsk::Conflicts);
        ui.separator();
        let last = self.count.saturating_sub(1);
        let why_not = self.why_not_moved();
        let up = if why_not.is_empty() && self.rank == 0 { "It is the first mod already" } else { why_not };
        let down = if why_not.is_empty() && self.rank >= last { "It is the last mod already" } else { why_not };
        offer(ui, up, &hints::mods::TO_TOP, RowAsk::MoveTo(0));
        offer(ui, up, &hints::mods::MOVE_UP, RowAsk::MoveTo(self.rank.saturating_sub(1)));
        offer(ui, down, &hints::mods::MOVE_DOWN, RowAsk::MoveTo(self.rank.saturating_add(1)));
        offer(ui, down, &hints::mods::TO_BOTTOM, RowAsk::MoveTo(last));
        ui.separator();
        offer(ui, "", &hints::mods::REMOVE_FROM_PROFILE, RowAsk::Remove);
        return ask;
    }

    /// The keyboard, on the row that has it: Alt with the arrows moves the mod,
    /// Space switches it, and Enter opens its details.
    fn keys(&self, ui: &egui::Ui, response: &egui::Response) -> Option<RowAsk>
    {
        if !response.has_focus()
        {
            return None;
        }
        let (up, down, space, enter) = ui.input_mut(|input| {
            return (
                input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowUp),
                input.consume_key(egui::Modifiers::ALT, egui::Key::ArrowDown),
                input.key_pressed(egui::Key::Space),
                input.key_pressed(egui::Key::Enter),
            );
        });
        let last = self.count.saturating_sub(1);
        return match (up, down, space, enter)
        {
            (true, ..) if self.can_move && self.rank > 0 => Some(RowAsk::MoveTo(self.rank.saturating_sub(1))),
            (_, true, ..) if self.can_move && self.rank < last => Some(RowAsk::MoveTo(self.rank.saturating_add(1))),
            (_, _, true, _) => Some(RowAsk::Enable(!self.entry.enabled)),
            (_, _, _, true) => Some(RowAsk::Details),
            _ => None,
        };
    }
}

fn paint_rank(ui: &egui::Ui, middle: Pos2, rank: usize, color: Color32)
{
    let font = theme::strong_font(ui.style(), theme::SMALL_SIZE);
    ui.painter().text(middle, egui::Align2::CENTER_CENTER, rank.saturating_add(1), font, color);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_narrow_row_leaves_its_room_to_the_name()
    {
        assert_eq!(BeforeName::of(600.0), BeforeName { has_rank: true, has_picture: true, name_at: NAME_AT });
        assert_eq!(BeforeName::of(300.0), BeforeName { has_rank: true, has_picture: false, name_at: PICTURE_AT });
        let narrow = BeforeName::of(210.0);
        assert!(!narrow.has_rank && !narrow.has_picture);
        assert!(narrow.name_at >= SWITCH_AT + SWITCH_ROOM, "the switch stays");
    }
}
