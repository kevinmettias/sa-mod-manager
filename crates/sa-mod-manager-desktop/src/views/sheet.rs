//! A sheet: a window over the page that shows one thing. It has a head with the
//! name of the thing and its commands, and keeps its size whatever it shows.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, Rect, Sense, Stroke, UiBuilder, Vec2, pos2, vec2};
use super::hint::{Explained, Said};
use super::hints;
use super::icons::{ICON_SIDE, Icon, icon_button};
use super::mod_tile::{cut, paint_mod_tile};
use crate::theme::{self, Colors};

const HEAD_HEIGHT: f32 = 64.0;
const MARK_SIDE: f32 = 38.0;

/// The room at each side of what a sheet shows.
pub(super) const SHEET_MARGIN: f32 = 16.0;

/// A sheet leaves this much of the window free around it when it opens.
const FREE_AROUND: f32 = 28.0;

const LEAST_SIZE: Vec2 = vec2(640.0, 380.0);

/// What stands at the left of the head.
pub(super) enum Mark<'a>
{
    Icon(Icon),
    Mod { id: &'a str, picture: Option<egui::TextureId> },
}

pub(super) struct Sheet<'a>
{
    pub(super) id: egui::Id,
    pub(super) mark: Mark<'a>,
    pub(super) title: &'a str,
    /// The smaller words below the title.
    pub(super) told: &'a str,
    pub(super) size: Vec2,
    /// Whether a click beside it closes it.
    pub(super) is_left_by_click: bool,
}

impl Sheet<'_>
{
    /// Draw it, and say whether it stays open. The command drawn first stands
    /// next to the cross.
    pub(super) fn show(self, context: &egui::Context, commands: impl FnOnce(&mut egui::Ui), draw: impl FnOnce(&mut egui::Ui)) -> bool
    {
        let mut is_closed = is_left_by_key(context, self.id);
        is_closed |= is_shade_clicked(context, self.id) && self.is_left_by_click;
        let screen = context.screen_rect();
        let size = self.size.min(screen.shrink(FREE_AROUND).size()).max(LEAST_SIZE);
        let style = context.style();
        let colors = Colors::of(&style.visuals);
        let window = egui::Window::new(self.title)
            .id(self.id)
            .title_bar(false)
            .frame(egui::Frame::window(&style).fill(colors.window).inner_margin(Margin::ZERO))
            .resizable(true)
            .min_size(LEAST_SIZE)
            .default_rect(Rect::from_center_size(screen.center(), size));
        window.show(context, |ui| {
            let room = ui.available_rect_before_wrap();
            // Taken as a whole: what is shown never pushes the window wider or taller.
            ui.allocate_rect(room, Sense::hover());
            let (head, below) = room.split_top_bottom_at_y(room.top() + HEAD_HEIGHT);
            is_closed |= self.head(ui, head, commands);
            let mut body = ui.new_child(UiBuilder::new().max_rect(below).layout(Layout::top_down(Align::Min)));
            body.set_clip_rect(below.intersect(ui.clip_rect()));
            body.spacing_mut().item_spacing.y = 0.0;
            draw(&mut body);
        });
        return !is_closed;
    }

    /// The head, and whether its cross was clicked.
    fn head(&self, ui: &mut egui::Ui, area: Rect, commands: impl FnOnce(&mut egui::Ui)) -> bool
    {
        let colors = theme::colors(ui);
        let corner = CornerRadius { nw: theme::CARD_CORNER, ne: theme::CARD_CORNER, sw: 0, se: 0 };
        ui.painter().rect_filled(area, corner, colors.surface);
        ui.painter().hline(area.x_range(), area.bottom(), Stroke::new(1.0_f32, colors.line));

        let inside = area.shrink2(vec2(SHEET_MARGIN, 0.0));
        let mut right = ui.new_child(UiBuilder::new().max_rect(inside).layout(Layout::right_to_left(Align::Center)));
        right.spacing_mut().item_spacing.x = 6.0;
        let is_closed = icon_button(&mut right, Icon::Close, &hints::window::SHEET_CLOSE).clicked();
        commands(&mut right);
        let end = right.min_rect().left() - 12.0;

        let middle = area.center().y;
        let mark = Rect::from_center_size(pos2(inside.left() + MARK_SIDE / 2.0, middle), Vec2::splat(MARK_SIDE));
        match self.mark
        {
            Mark::Mod { id, picture } => paint_mod_tile(ui, mark, [id, self.title], picture, 1.0),
            Mark::Icon(icon) =>
            {
                ui.painter().rect_filled(mark, CornerRadius::same(theme::CONTROL_CORNER), theme::mixed(colors.surface, colors.accent, 0.16));
                icon.paint(ui.painter(), mark.center(), ICON_SIDE * 1.2, colors.accent);
            }
        }

        let left = mark.right() + 12.0;
        let width = end - left;
        let title = cut(ui, self.title, theme::strong_font(ui.style(), theme::SUBTITLE_SIZE), colors.text, width);
        let told = cut(ui, self.told, egui::FontId::proportional(theme::SMALL_SIZE), colors.muted, width);
        let told_height = if self.told.is_empty() { 0.0 } else { told.size().y + 1.0 };
        let top = middle - (title.size().y + told_height) / 2.0;
        let words = Rect::from_min_max(pos2(left, area.top()), pos2(end.max(left), area.bottom()));
        let response = ui.interact(words, self.id.with("words"), Sense::hover());
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, self.title));
        let below = top + title.size().y + 1.0;
        ui.painter().galley(pos2(left, top), title, colors.text);
        if !self.told.is_empty()
        {
            ui.painter().galley(pos2(left, below), told, colors.muted);
            response.explained(Said::from(self.title).now(self.told));
        }
        return is_closed;
    }
}

/// The strip below the head: what can be looked at, and what can be done.
pub(super) fn sheet_strip(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui))
{
    let strip = egui::Frame::new().inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        draw(ui);
    });
    let area = strip.response.rect;
    ui.painter().hline(area.x_range(), area.bottom(), Stroke::new(1.0_f32, theme::colors(ui).line));
}

/// The page steps back behind the sheet, and hears of no click meanwhile.
fn is_shade_clicked(context: &egui::Context, id: egui::Id) -> bool
{
    let screen = context.screen_rect();
    let strength = if context.style().visuals.dark_mode { 130 } else { 70 };
    let shade = egui::Area::new(id.with("shade")).order(egui::Order::Middle).fixed_pos(screen.min).constrain(false);
    let shown = shade.show(context, |ui| {
        let (area, response) = ui.allocate_exact_size(screen.size(), Sense::click());
        ui.painter().rect_filled(area, CornerRadius::ZERO, Color32::from_black_alpha(strength));
        return response.clicked();
    });
    // A click would bring the shade itself to the front.
    context.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
    return shown.inner;
}

/// Escape leaves the sheet in front. A field that is typed into, an open menu
/// and a question over the sheet have the key first.
fn is_left_by_key(context: &egui::Context, id: egui::Id) -> bool
{
    // egui takes the focus away before anybody hears of the key, so what counts
    // is whether something had it in the frame before.
    let was_busy_id = id.with("was_busy");
    let was_busy = context.data(|data| return data.get_temp::<bool>(was_busy_id)).unwrap_or(false);
    let is_busy = context.memory(|memory| {
        return memory.focused().is_some() || memory.any_popup_open() || memory.top_modal_layer().is_some();
    });
    context.data_mut(|data| data.insert_temp(was_busy_id, is_busy));
    let is_in_front = context.top_layer_id() == Some(egui::LayerId::new(egui::Order::Middle, id));
    return is_in_front
        && !was_busy
        && !is_busy
        && context.input_mut(|input| return input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Draw a sheet that shows a block of `height`, and tell whether it stays
    /// open and how big its window is.
    fn frame(context: &egui::Context, events: Vec<egui::Event>, height: f32, text: &mut String) -> (bool, Vec2)
    {
        let id = egui::Id::new("sheet");
        let screen_rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 900.0));
        let mut is_open = true;
        let input = egui::RawInput { screen_rect: Some(screen_rect), events, ..egui::RawInput::default() };
        let _ = context.run(input, |context| {
            let size = vec2(700.0, 500.0);
            let sheet = Sheet { id, mark: Mark::Icon(Icon::Saves), title: "A save", told: "of today", size, is_left_by_click: true };
            is_open = sheet.show(context, |_| {}, |ui| {
                ui.add(egui::TextEdit::singleline(text).id(egui::Id::new("typed")));
                ui.allocate_space(vec2(3000.0, height));
            });
        });
        let size = context.memory(|memory| return memory.area_rect(id)).map_or(Vec2::ZERO, |area| return area.size());
        return (is_open, size);
    }

    fn escape() -> Vec<egui::Event>
    {
        let key = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        return vec![key];
    }

    #[test]
    fn a_sheet_keeps_its_size_whatever_it_shows()
    {
        let context = egui::Context::default();
        let mut text = String::new();
        frame(&context, Vec::new(), 10.0, &mut text);
        let (_, low) = frame(&context, Vec::new(), 10.0, &mut text);
        frame(&context, Vec::new(), 4000.0, &mut text);
        let (_, tall) = frame(&context, Vec::new(), 4000.0, &mut text);
        assert!((low - tall).length() < 1.0, "{low:?} and {tall:?}");
        assert!((low.x - 700.0).abs() < 6.0 && (low.y - 500.0).abs() < 6.0, "{low:?}");
    }

    #[test]
    fn a_click_beside_a_sheet_closes_it_and_one_on_it_does_not()
    {
        let context = egui::Context::default();
        let mut text = String::new();
        frame(&context, Vec::new(), 10.0, &mut text);
        frame(&context, Vec::new(), 10.0, &mut text);
        for (place, stays) in [(pos2(600.0, 600.0), true), (pos2(20.0, 20.0), false)]
        {
            let button = |pressed: bool| {
                return egui::Event::PointerButton { pos: place, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            };
            frame(&context, vec![egui::Event::PointerMoved(place)], 10.0, &mut text);
            frame(&context, vec![button(true)], 10.0, &mut text);
            assert_eq!(frame(&context, vec![button(false)], 10.0, &mut text).0, stays, "a click at {place:?}");
        }
    }

    #[test]
    fn escape_closes_a_sheet_once_nothing_is_typed_into()
    {
        let context = egui::Context::default();
        let mut text = String::new();
        frame(&context, Vec::new(), 10.0, &mut text);
        frame(&context, Vec::new(), 10.0, &mut text);
        context.memory_mut(|memory| memory.request_focus(egui::Id::new("typed")));
        frame(&context, Vec::new(), 10.0, &mut text);
        frame(&context, Vec::new(), 10.0, &mut text);
        assert!(frame(&context, escape(), 10.0, &mut text).0, "the first one leaves the field");
        frame(&context, Vec::new(), 10.0, &mut text);
        assert!(!frame(&context, escape(), 10.0, &mut text).0);
    }
}
