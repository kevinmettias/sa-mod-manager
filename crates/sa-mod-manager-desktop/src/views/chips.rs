//! Chips: small rounded choices with an optional count, and the line of them
//! of which one is chosen.

use eframe::egui::{self, Color32, CornerRadius, Stroke, pos2, vec2};
use super::super::theme::{self, colors};
use super::icons::Icon;

const CHIP_HEIGHT: f32 = 28.0;
const CHIP_PADDING: f32 = 11.0;
const CHIP_ICON: f32 = 14.0;
const CHIP_GAP: f32 = 6.0;

/// One choice.
pub(super) struct Chip<'a>
{
    text: &'a str,
    count: Option<usize>,
    icon: Option<Icon>,
    dot: Option<Color32>,
    is_on: bool,
}

impl<'a> Chip<'a>
{
    pub(super) fn new(text: &'a str, is_on: bool) -> Self
    {
        return Self { text, count: None, icon: None, dot: None, is_on };
    }

    /// How many things the choice stands for, behind its name.
    pub(super) fn count(mut self, count: usize) -> Self
    {
        self.count = Some(count);
        return self;
    }

    pub(super) fn icon(mut self, icon: Icon) -> Self
    {
        self.icon = Some(icon);
        return self;
    }

    /// A spot of the colour that the choice has elsewhere.
    pub(super) fn dot(mut self, color: Color32) -> Self
    {
        self.dot = Some(color);
        return self;
    }

    pub(super) fn show(self, ui: &mut egui::Ui) -> egui::Response
    {
        let colors = colors(ui);
        let font = if self.is_on { theme::strong_font(ui.style(), theme::SMALL_SIZE) } else { egui::FontId::proportional(theme::SMALL_SIZE) };
        let text = ui.painter().layout_no_wrap(self.text.to_string(), font, Color32::PLACEHOLDER);
        let count = self.count.map(|count| {
            let font = egui::FontId::proportional(theme::TINY_SIZE);
            return ui.painter().layout_no_wrap(count.to_string(), font, Color32::PLACEHOLDER);
        });
        let icon_room = if self.icon.is_some() || self.dot.is_some() { CHIP_ICON + CHIP_GAP } else { 0.0 };
        let count_room = count.as_ref().map_or(0.0, |count| return count.size().x + CHIP_GAP);
        let width = CHIP_PADDING * 2.0 + icon_room + text.size().x + count_room;
        let (cell, response) = ui.allocate_exact_size(vec2(width, CHIP_HEIGHT), egui::Sense::click());
        let is_enabled = ui.is_enabled();
        response.widget_info(|| {
            return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, is_enabled, self.is_on, self.text);
        });
        let is_near = response.hovered() || response.has_focus();
        let (fill, edge, ink, quiet) = match (self.is_on, is_near)
        {
            (true, _) => (colors.chosen, colors.accent, colors.text, colors.text),
            (false, true) => (colors.hovered, colors.faint, colors.text, colors.muted),
            (false, false) => (colors.raised, colors.line, colors.muted, colors.faint),
        };
        let painter = ui.painter();
        let corner = CornerRadius::same(theme::CONTROL_CORNER);
        painter.rect(cell, corner, fill, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
        let middle = cell.center().y;
        let mut left = cell.left() + CHIP_PADDING;
        let icon_at = pos2(left + CHIP_ICON / 2.0, middle);
        if let Some(icon) = self.icon
        {
            icon.paint(painter, icon_at, CHIP_ICON, if self.is_on { colors.accent } else { ink });
        }
        else if let Some(color) = self.dot
        {
            painter.circle_filled(icon_at, CHIP_ICON * 0.3, color);
        }
        left += icon_room;
        let text_width = text.size().x;
        painter.galley(pos2(left, middle - text.size().y / 2.0), text, ink);
        if let Some(count) = count
        {
            painter.galley(pos2(left + text_width + CHIP_GAP, middle - count.size().y / 2.0), count, quiet);
        }
        return response;
    }
}

/// A choice that sets `value` to `own` when it is clicked.
pub(super) fn choice<Value: PartialEq>(ui: &mut egui::Ui, value: &mut Value, own: Value, text: &str, count: Option<usize>) -> egui::Response
{
    let mut chip = Chip::new(text, *value == own);
    chip.count = count;
    let response = chip.show(ui);
    if response.clicked()
    {
        *value = own;
    }
    return response;
}

/// A choice that is on or off by itself.
pub(super) fn toggle(ui: &mut egui::Ui, is_on: &mut bool, icon: Icon, text: &str) -> egui::Response
{
    let response = Chip::new(text, *is_on).icon(icon).show(ui);
    if response.clicked()
    {
        *is_on = !*is_on;
    }
    return response;
}

/// A small word on a tinted ground, that says what something is.
pub(super) fn badge(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response
{
    let ground = theme::mixed(colors(ui).surface, color, 0.2);
    let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
    let ink = if ui.visuals().dark_mode { theme::mixed(color, Color32::WHITE, 0.25) } else { theme::mixed(color, Color32::BLACK, 0.35) };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, ink);
    let (cell, response) = ui.allocate_exact_size(galley.size() + vec2(12.0, 5.0), egui::Sense::hover());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    ui.painter().rect_filled(cell, CornerRadius::same(5), ground);
    ui.painter().galley(cell.center() - galley.size() / 2.0, galley, ink);
    return response;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_click_on_a_chip_chooses_it_and_a_second_changes_nothing()
    {
        let context = egui::Context::default();
        let mut chosen = 1;
        let mut place = egui::Pos2::ZERO;
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput { events, ..Default::default() };
            let _ = context.run(input, |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    choice(ui, &mut chosen, 1, "One", None);
                    place = choice(ui, &mut chosen, 2, "Two", Some(7)).rect.center();
                });
            });
            return (chosen, place);
        };
        let (before, at) = frame(Vec::new());
        assert_eq!(before, 1);
        for _ in 0..2
        {
            let button = |pressed: bool| {
                return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            };
            frame(vec![egui::Event::PointerMoved(at), button(true)]);
            assert_eq!(frame(vec![button(false)]).0, 2);
        }
    }
}
