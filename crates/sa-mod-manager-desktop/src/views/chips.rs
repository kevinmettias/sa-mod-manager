//! Chips: small rounded choices with an optional count, the line of them of
//! which one is chosen, and the list to pick one of many names from.

use eframe::egui::{self, Color32, CornerRadius, Stroke, pos2, vec2};
use super::compact_text::as_sentence;
use super::page_parts::{picker, thousands};
use super::super::theme::{self, colors};
use super::hint::Explained;
use super::hints::map_lists as hints;
use super::icons::Icon;
use super::state_marks::CategoryLook;
use crate::capabilities::world_map::regions::Tally;

const CHIP_HEIGHT: f32 = 28.0;
const CHIP_PADDING: f32 = 11.0;
const CHIP_ICON: f32 = 14.0;
const CHIP_TILE: f32 = 18.0;
const CHIP_GAP: f32 = 6.0;

/// The room at both sides of a segment, and the dot in the colour of what it stands for.
const SEGMENT_PADDING: f32 = 11.0;
const SEGMENT_MARK: f32 = 7.0;

/// The list that opens from a picker, and one name in it.
const PICKER_LIST: egui::Vec2 = vec2(260.0, 460.0);
const PICKER_ROW: f32 = 27.0;

/// One choice.
pub(super) struct Chip<'a>
{
    text: &'a str,
    /// What it says where the whole text would begin a line of its own.
    shorter: Option<&'a str>,
    /// How many things the choice stands for, or how much, behind its name.
    count: Option<String>,
    icon: Option<Icon>,
    /// The tile of a category or of an item, in the place of the icon.
    tile: Option<CategoryLook<'a>>,
    is_on: bool,
    /// The number is a warning.
    is_warning: bool,
}

impl<'a> Chip<'a>
{
    pub(super) fn new(text: &'a str, is_on: bool) -> Self
    {
        return Self { text, shorter: None, count: None, icon: None, tile: None, is_on, is_warning: false };
    }

    pub(super) fn or_shorter(mut self, shorter: &'a str) -> Self
    {
        self.shorter = Some(shorter);
        return self;
    }

    pub(super) fn icon(mut self, icon: Icon) -> Self
    {
        self.icon = Some(icon);
        return self;
    }

    pub(super) fn tile(mut self, look: CategoryLook<'a>) -> Self
    {
        self.tile = Some(look);
        return self;
    }

    /// Show the number as a warning.
    pub(super) fn warning(mut self) -> Self
    {
        self.is_warning = true;
        return self;
    }

    pub(super) fn count(mut self, count: String) -> Self
    {
        self.count = Some(count);
        return self;
    }

    pub(super) fn show(self, ui: &mut egui::Ui) -> egui::Response
    {
        let colors = colors(ui);
        let count = self.count.as_ref().map(|count| {
            let font = egui::FontId::proportional(theme::TINY_SIZE);
            return ui.painter().layout_no_wrap(count.clone(), font, Color32::PLACEHOLDER);
        });
        let icon_room = match (self.tile, self.icon)
        {
            (Some(_), _) => CHIP_TILE + CHIP_GAP,
            (None, Some(_)) => CHIP_ICON + CHIP_GAP,
            (None, None) => 0.0,
        };
        let count_room = count.as_ref().map_or(0.0, |count| return count.size().x + CHIP_GAP);
        let beside = CHIP_PADDING * 2.0 + icon_room + count_room;
        // Every chip has room for its strong letters: none moves when another is chosen.
        let written = |text: &str| {
            let strong = ui.painter().layout_no_wrap(text.to_string(), theme::strong_font(ui.style(), theme::SMALL_SIZE), Color32::PLACEHOLDER);
            let plain = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(theme::SMALL_SIZE), Color32::PLACEHOLDER);
            let width = strong.size().x.max(plain.size().x);
            return (if self.is_on { strong } else { plain }, width);
        };
        let whole = written(self.text);
        let room = ui.available_size_before_wrap().x - beside;
        let (text, text_width) = self.shorter.filter(|_| return whole.1 > room).map_or(whole, written);
        let width = beside + text_width;
        let (cell, response) = ui.allocate_exact_size(vec2(width, CHIP_HEIGHT), egui::Sense::click());
        let is_enabled = ui.is_enabled();
        response.widget_info(|| {
            return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, is_enabled, self.is_on, self.text);
        });
        let is_near = response.hovered() || response.has_focus();
        // Its colours go from one state to the other, and do not jump.
        let near = ui.ctx().animate_bool(response.id.with("near"), is_near);
        let on = ui.ctx().animate_bool(response.id.with("on"), self.is_on);
        let between = |off: Color32, pointed: Color32, chosen: Color32| return theme::mixed(theme::mixed(off, pointed, near), chosen, on);
        let fill = between(colors.raised, colors.hovered, colors.chosen);
        let edge = between(colors.line, colors.faint, colors.accent);
        // One that is off can be switched on, and does not look as if it could not.
        let ink = between(theme::mixed(colors.muted, colors.text, 0.55), colors.text, colors.text);
        let quiet = if self.is_warning { theme::ink(ui, colors.warning) } else { between(colors.muted, colors.muted, colors.text) };
        let painter = ui.painter();
        let corner = CornerRadius::same(theme::CONTROL_CORNER);
        painter.rect(cell, corner, fill, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
        let middle = cell.center().y;
        let mut left = cell.left() + CHIP_PADDING;
        let icon_at = pos2(left + (icon_room - CHIP_GAP) / 2.0, middle);
        if let Some(look) = self.tile
        {
            look.paint_tile(painter, egui::Rect::from_center_size(icon_at, egui::Vec2::splat(CHIP_TILE)));
        }
        else if let Some(icon) = self.icon
        {
            let sign = match (self.is_warning, self.is_on)
            {
                (true, _) => quiet,
                (false, true) => colors.accent,
                (false, false) => ink,
            };
            icon.paint(painter, icon_at, CHIP_ICON, sign);
        }
        left += icon_room;
        painter.galley(pos2(left + (text_width - text.size().x) / 2.0, middle - text.size().y / 2.0), text, ink);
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
    chip.count = count.map(thousands);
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

/// One of a few things of which always exactly one is chosen, beside each other on one
/// plate. `mark` is the colour that the thing has elsewhere.
pub(super) struct Segment<'a>
{
    pub(super) name: &'a str,
    pub(super) mark: Color32,
    pub(super) is_chosen: bool,
}

/// Draw the segments, and give the response of each in their order.
pub(super) fn segments(ui: &mut egui::Ui, shown: &[Segment<'_>]) -> Vec<egui::Response>
{
    let colors = colors(ui);
    let is_enabled = ui.is_enabled();
    let words: Vec<_> = shown
        .iter()
        .map(|segment| {
            let font = if segment.is_chosen { theme::strong_font(ui.style(), theme::SMALL_SIZE) } else { egui::FontId::proportional(theme::SMALL_SIZE) };
            return ui.painter().layout_no_wrap(segment.name.to_string(), font, Color32::PLACEHOLDER);
        })
        .collect();
    let width_of = |words: &std::sync::Arc<egui::Galley>| return SEGMENT_PADDING * 2.0 + SEGMENT_MARK + CHIP_GAP + words.size().x;
    let height = ui.spacing().interact_size.y;
    let (plate, _) = ui.allocate_exact_size(vec2(words.iter().map(width_of).sum(), height), egui::Sense::hover());
    let corner = CornerRadius::same(theme::CONTROL_CORNER);
    ui.painter().rect(plate, corner, colors.sunken, Stroke::new(1.0_f32, colors.line), egui::StrokeKind::Inside);
    let mut left = plate.left();
    let mut responses = Vec::with_capacity(shown.len());
    for (segment, words) in shown.iter().zip(words)
    {
        let cell = egui::Rect::from_min_size(pos2(left, plate.top()), vec2(width_of(&words), height));
        left = cell.right();
        let response = ui.interact(cell, ui.id().with(("segment", segment.name)), egui::Sense::click());
        response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::RadioButton, is_enabled, segment.is_chosen, segment.name));
        let is_near = response.hovered() || response.has_focus();
        let ink = match (segment.is_chosen, is_near)
        {
            (true, _) =>
            {
                ui.painter().rect(cell, corner, colors.chosen, Stroke::new(1.0_f32, colors.accent), egui::StrokeKind::Inside);
                colors.text
            }
            (false, true) =>
            {
                ui.painter().rect_filled(cell.shrink(2.0), corner, colors.hovered);
                colors.text
            }
            (false, false) => colors.muted,
        };
        let mark_at = pos2(cell.left() + SEGMENT_PADDING + SEGMENT_MARK / 2.0, cell.center().y);
        ui.painter().circle_filled(mark_at, SEGMENT_MARK / 2.0, segment.mark);
        let words_at = pos2(mark_at.x + SEGMENT_MARK / 2.0 + CHIP_GAP, cell.center().y - words.size().y / 2.0);
        ui.painter().galley(words_at, words, ink);
        responses.push(response.on_hover_cursor(egui::CursorIcon::PointingHand));
    }
    return responses;
}

/// Which name of many is picked, or none of them.
pub(super) struct NamePicker<'a>
{
    /// What tells this picker from the others.
    pub(super) id: &'a str,
    pub(super) width: f32,
    /// What stands for none of the names.
    pub(super) any: &'a str,
    /// What stands before the picked name.
    pub(super) before: &'a str,
}

impl NamePicker<'_>
{
    /// The box with the picked name. Its list tells how much of each is done.
    pub(super) fn show(&self, ui: &mut egui::Ui, picked: &mut Option<String>, names: &[(&str, Tally)]) -> egui::Response
    {
        let text = picked.as_ref().map_or_else(|| return self.any.to_string(), |name| return format!("{}{name}", self.before));
        let list = picker(self.id).selected_text(text).width(self.width).truncate().height(PICKER_LIST.y);
        // A box shortens its text to the room it is in, and grows with it otherwise.
        let room = vec2(self.width, ui.spacing().interact_size.y);
        let shown = ui.allocate_ui_with_layout(room, egui::Layout::left_to_right(egui::Align::Center), |ui| return list.show_ui(ui, |ui| {
            ui.set_min_width(PICKER_LIST.x);
            ui.spacing_mut().item_spacing.y = 1.0;
            if picker_row(ui, self.any, None, picked.is_none()).explained(hints::ANY_NAME.named(self.any)).clicked()
            {
                *picked = None;
            }
            for (name, tally) in names
            {
                let said = hints::ONE_NAME.named(*name).now(as_sentence(&tally.in_words()));
                if picker_row(ui, name, Some(tally), picked.as_deref() == Some(*name)).explained(said).clicked()
                {
                    *picked = Some((*name).to_string());
                }
            }
        })).inner;
        return shown.response;
    }
}

/// One name with how much of it is done, at the right.
fn picker_row(ui: &mut egui::Ui, name: &str, tally: Option<&Tally>, is_picked: bool) -> egui::Response
{
    let figures = tally.map(|tally| return (tally.figures().replace('/', " / "), tally.is_complete()));
    return figured_row(ui, name, figures, is_picked);
}

/// One name of a list with a number at the right, where there is one.
pub(super) fn counted_row(ui: &mut egui::Ui, name: &str, count: Option<usize>, is_picked: bool) -> egui::Response
{
    return figured_row(ui, name, count.map(|count| return (thousands(count), false)), is_picked);
}

/// One name with a word on it at the right.
pub(super) fn noted_row(ui: &mut egui::Ui, name: &str, note: &str, is_picked: bool) -> egui::Response
{
    return figured_row(ui, name, Some((note.to_string(), false)), is_picked);
}

/// One name with figures at the right, and whether they say that all is done.
fn figured_row(ui: &mut egui::Ui, name: &str, figures: Option<(String, bool)>, is_picked: bool) -> egui::Response
{
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), PICKER_ROW), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_picked, name));
    let colors = colors(ui);
    let is_near = response.hovered() || response.has_focus();
    let painter = ui.painter();
    if is_picked || is_near
    {
        painter.rect_filled(row, CornerRadius::same(theme::CONTROL_CORNER), if is_picked { colors.chosen } else { colors.hovered });
    }
    let middle = row.center().y;
    let mut right = row.right() - 8.0;
    if let Some((figures, is_complete)) = figures
    {
        let ink = if is_complete { colors.done } else { colors.muted };
        let figures = painter.layout_no_wrap(figures, egui::FontId::proportional(theme::SMALL_SIZE), ink);
        right -= figures.size().x;
        painter.galley(pos2(right, middle - figures.size().y / 2.0), figures, ink);
        if is_complete
        {
            right -= 16.0;
            Icon::Check.paint(painter, pos2(right + 5.0, middle), 13.0, colors.done);
        }
    }
    let left = row.left() + 9.0;
    let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), egui::TextStyle::Body.resolve(ui.style()), colors.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width((right - 10.0 - left).max(0.0));
    let name = ui.fonts(|fonts| return fonts.layout_job(job));
    painter.galley(pos2(left, middle - name.size().y / 2.0), name, colors.text);
    return response;
}

/// What stands at both sides of the word of a badge, together.
const BADGE_MARGIN: f32 = 12.0;

/// How wide `badge` draws this word.
pub(super) fn badge_width(ui: &egui::Ui, text: &str) -> f32
{
    let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
    return ui.painter().layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER).size().x + BADGE_MARGIN;
}

/// A small word on a tinted ground, that says what something is.
pub(super) fn badge(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response
{
    let ground = theme::mixed(colors(ui).surface, color, 0.2);
    let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
    let ink = if ui.visuals().dark_mode { theme::mixed(color, Color32::WHITE, 0.25) } else { theme::mixed(color, Color32::BLACK, 0.35) };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, ink);
    let (cell, response) = ui.allocate_exact_size(vec2(galley.size().x + BADGE_MARGIN, galley.size().y + 5.0), egui::Sense::hover());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    ui.painter().rect_filled(cell, CornerRadius::same(5), ground);
    let middle = egui::Align2::CENTER_CENTER.anchor_size(cell.center(), galley.size());
    ui.painter().galley(middle.min, galley, ink);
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

    /// Boxes side by side share the room of a sidebar, which would grow with every frame if
    /// one asked for more.
    #[test]
    fn a_box_with_names_shortens_the_picked_one_and_stays_as_wide_as_it_was_told()
    {
        for name in ["Ann", "Somebody with a name that is far too long for a box like this one"]
        {
            let mut widths = Vec::new();
            let _ = egui::Context::default().run(egui::RawInput::default(), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    ui.horizontal(|ui| {
                        for id in ["one", "two", "three"]
                        {
                            let picker = NamePicker { id, width: 110.0, any: "Everywhere", before: "From " };
                            widths.push(picker.show(ui, &mut Some(name.to_string()), &[]).rect.width());
                        }
                    });
                });
            });
            assert!(!widths.is_empty() && widths.iter().all(|width| return (width - 110.0).abs() < 1.0), "{name}: {widths:?}");
        }
    }

    #[test]
    fn a_chip_says_less_where_the_whole_text_does_not_fit()
    {
        let context = egui::Context::default();
        let mut widths = Vec::new();
        let _ = context.run(egui::RawInput::default(), |context| {
            widths.clear();
            egui::CentralPanel::default().show(context, |ui| {
                for room in [400.0, 120.0]
                {
                    let place = egui::Rect::from_min_size(ui.max_rect().min, vec2(room, CHIP_HEIGHT));
                    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    widths.push(Chip::new("A choice with a rather long name", false).or_shorter("A choice").show(&mut row).rect.width());
                }
            });
        });
        assert!(matches!(widths.as_slice(), [whole, shorter] if *whole > 120.0 && *shorter <= 120.0), "{widths:?}");
    }
}
