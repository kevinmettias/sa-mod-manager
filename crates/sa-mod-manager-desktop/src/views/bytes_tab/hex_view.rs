//! The bytes themselves: sixteen in a line, once in hex and once as text, with a bar to scroll that goes
//! through a file of any size.

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, pos2, vec2};
use super::super::super::window::{BytesPanelState, BytesSide, COLUMNS, TypedInto, place_of};
use super::super::cards::card_frame;
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::ink_of;
use super::typing::take_keys;
use crate::byte_editing::source::ByteSource;
use crate::prelude::AppError;
use crate::theme::{self, colors};

const FONT_SIZE: f32 = 13.0;
const ROW_HEIGHT: f32 = 20.0;
const HEAD_HEIGHT: f32 = 22.0;
const BAR_WIDTH: f32 = 12.0;
const BAR_GAP: f32 = 8.0;
const LEAST_THUMB: f32 = 24.0;

/// Where the columns of a line are.
struct Places
{
    area: Rect,
    letter: f32,
    digits: usize,
}

impl Places
{
    fn hex_left(&self, column: u64) -> f32
    {
        // cast: allow a column is below sixteen
        let column = column as f32;
        // A little more room after the eighth byte.
        let half = if column >= 8.0 { 1.0 } else { 0.0 };
        // cast: allow an address has at most sixteen digits
        return self.area.left() + self.letter * (self.digits as f32 + 2.0 + column * 3.0 + half);
    }

    fn text_left(&self, column: u64) -> f32
    {
        // cast: allow a column is below sixteen
        return self.hex_left(COLUMNS) + self.letter * (1.0 + column as f32);
    }

    /// The half of the line and the column that a point is over.
    fn under(&self, at: Pos2) -> (TypedInto, u64)
    {
        let is_text = at.x >= self.text_left(0) - self.letter * 0.5;
        let nearest = |left: &dyn Fn(u64) -> f32| return (0..COLUMNS).rev().find(|column| return at.x >= left(*column)).unwrap_or(0);
        return if is_text
        {
            (TypedInto::Text, nearest(&|column| return self.text_left(column)))
        }
        else
        {
            (TypedInto::Hex, nearest(&|column| return self.hex_left(column) - self.letter * 0.5))
        };
    }
}

fn wide(number: usize) -> u64
{
    return u64::try_from(number).unwrap_or(u64::MAX);
}

fn digits_of(end: u64) -> usize
{
    return format!("{end:X}").len().max(8);
}

/// How wide the card around the lines has to be to show all of them.
pub(super) fn whole_width(ui: &egui::Ui, panel: &BytesPanelState) -> f32
{
    let end = panel.open.as_ref().map_or(0, |open| return open.file.document.end());
    let letter = ui.fonts(|fonts| return fonts.glyph_width(&FontId::monospace(FONT_SIZE), '0'));
    let places = Places { area: Rect::from_min_size(Pos2::ZERO, vec2(0.0, 0.0)), letter, digits: digits_of(end) };
    let frame = card_frame(ui);
    return places.text_left(COLUMNS) + BAR_GAP + BAR_WIDTH + frame.inner_margin.sum().x + 2.0 * frame.stroke.width;
}

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let Some(end) = panel.open.as_ref().map(|open| return open.file.document.end()) else
    {
        return Ok(());
    };
    let font = FontId::monospace(FONT_SIZE);
    let letter = ui.fonts(|fonts| return fonts.glyph_width(&font, '0'));
    let (whole, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "The bytes of the file"));
    let bar = Rect::from_min_max(pos2(whole.right() - BAR_WIDTH, whole.top()), whole.max);
    // On the line above the bytes: over the bytes themselves it would be in the way.
    let head = Rect::from_min_size(whole.min, vec2(whole.width() - BAR_WIDTH, HEAD_HEIGHT));
    ui.interact(head, response.id.with("head"), Sense::hover()).explained(&hints::THE_BYTES);
    let area = Rect::from_min_max(whole.min, pos2(bar.left() - BAR_GAP, whole.max.y));
    let places = Places { area, letter, digits: digits_of(end) };
    // cast: allow a window has a few dozen lines
    let shown = (((area.height() - HEAD_HEIGHT) / ROW_HEIGHT).floor().max(1.0)) as u64;
    // One place behind the last byte is there to put bytes in.
    let rows = end.checked_div(COLUMNS).unwrap_or(0).saturating_add(1);
    let last_first = rows.saturating_sub(shown);
    let mut problem = take_keys(ui, panel, &response, shown);
    scroll(ui, panel, &response, bar, [rows, shown, last_first]);
    let pressed = response.interact_pointer_pos().filter(|at| return area.contains(*at));
    if let Some(at) = pressed
    {
        // cast: allow the line under the pointer is one of the shown ones
        let row = ((at.y - area.top() - HEAD_HEIGHT) / ROW_HEIGHT).floor().max(0.0) as u64;
        let (into, column) = places.under(at);
        let mut place = panel.first_row.saturating_add(row).saturating_mul(COLUMNS).saturating_add(column).min(end.saturating_sub(1));
        // The right button opens the menu for what is marked, and marks anew only outside of it.
        let is_for_menu = ui.input(|input| return input.pointer.secondary_down() || input.pointer.secondary_released());
        if is_for_menu && panel.marked().contains(&place)
        {
            place = panel.cursor;
        }
        panel.into = into;
        panel.half = None;
        let is_marking = response.dragged() && !response.drag_started() || ui.input(|input| return input.modifiers.shift);
        let keeps_marked = is_for_menu && place == panel.cursor;
        panel.cursor = place;
        if !is_marking && !keeps_marked
        {
            panel.anchor = place;
        }
        response.request_focus();
    }
    response.context_menu(|ui| {
        let (is_wanted, done) = super::change_side::menu(ui, panel);
        if is_wanted
        {
            panel.side = BytesSide::Change;
        }
        if done.is_err()
        {
            problem = done;
        }
    });
    paint(ui, panel, &places, &font, shown, response.has_focus());
    let hovered = response.hover_pos().filter(|at| return area.contains(*at) && at.y > area.top() + HEAD_HEIGHT);
    let named = hovered.and_then(|at| {
        // cast: allow the line under the pointer is one of the shown ones
        let row = ((at.y - area.top() - HEAD_HEIGHT) / ROW_HEIGHT).floor() as u64;
        let (into, column) = places.under(at);
        let place = panel.first_row.saturating_add(row).saturating_mul(COLUMNS).saturating_add(column);
        // cast: allow a window has a few dozen lines
        let top = area.top() + HEAD_HEIGHT + ROW_HEIGHT * row as f32;
        let (left, wide) = if into == TypedInto::Hex { (places.hex_left(column), 2.0 * letter) } else { (places.text_left(column), letter) };
        return Some((place, Rect::from_min_size(pos2(left, top), vec2(wide, ROW_HEIGHT)), named_at(panel, place)?));
    });
    if let Some((place, byte, (name, value))) = named
    {
        // The card belongs to the byte, and stands beside it and not beside the whole view.
        ui.interact(byte, response.id.with(("named", place)), Sense::hover()).explained_by(|ui| {
            ui.label(theme::strong(ui, &name, theme::BODY_SIZE));
            ui.label(theme::muted(ui, &value));
        });
    }
    return problem;
}

/// The name that a byte has, from the person, a template or a package, and what stands there.
fn named_at(panel: &BytesPanelState, at: u64) -> Option<(String, String)>
{
    let open = panel.open.as_ref()?;
    if let Some(note) = open.notes.iter().find(|note| return note.place().contains(&at))
    {
        return Some((note.name.clone(), note.value(&open.file.document).unwrap_or_default()));
    }
    let run = panel.templates.run.as_ref().filter(|_| return panel.side == BytesSide::Template);
    if let Some(row) = run.and_then(|run| return run.rows.iter().find(|row| return !row.has_children && row.place().contains(&at)))
    {
        return Some((row.field.name.clone(), row.value.clone()));
    }
    return panel.field_at(at).map(|field| return (field.path.clone(), field.shown()));
}

/// The wheel, the bar, and following the cursor.
fn scroll(ui: &egui::Ui, panel: &mut BytesPanelState, response: &egui::Response, bar: Rect, [rows, shown, last_first]: [u64; 3])
{
    if response.hovered()
    {
        let turned = ui.input(|input| return input.smooth_scroll_delta.y) / ROW_HEIGHT;
        let id = response.id.with("turned");
        let turned = turned + ui.data(|data| return data.get_temp::<f32>(id)).unwrap_or(0.0);
        let whole = turned.trunc();
        ui.data_mut(|data| data.insert_temp(id, turned - whole));
        // cast: allow a wheel turns a few lines at once
        panel.first_row = panel.first_row.saturating_add_signed((-whole) as i64);
    }
    let cursor_row = panel.cursor.checked_div(COLUMNS).unwrap_or(0);
    if std::mem::take(&mut panel.follows_cursor) && !(panel.first_row..panel.first_row.saturating_add(shown)).contains(&cursor_row)
    {
        let is_near = cursor_row.abs_diff(panel.first_row) <= shown.saturating_mul(2);
        panel.first_row = match (is_near, cursor_row < panel.first_row)
        {
            (true, true) => cursor_row,
            (true, false) => cursor_row.saturating_add(1).saturating_sub(shown),
            (false, _) => cursor_row.saturating_sub(shown.checked_div(3).unwrap_or(0)),
        };
    }
    let is_on_bar = response.interact_pointer_pos().filter(|at| return bar.x_range().contains(at.x));
    // cast: allow the bar is a few hundred pixels, so what a float loses is less than one
    let part = (shown as f32 / rows as f32).min(1.0);
    let thumb = (bar.height() * part).max(LEAST_THUMB).min(bar.height());
    let way = (bar.height() - thumb).max(1.0);
    if let Some(at) = is_on_bar
    {
        let share = f64::from(((at.y - bar.top() - thumb / 2.0) / way).clamp(0.0, 1.0));
        // cast: allow a line of the file is well below what a double counts without a gap
        panel.first_row = (share * last_first as f64).round() as u64;
    }
    panel.first_row = panel.first_row.min(last_first);
    if part < 1.0
    {
        // cast: allow the bar is a few hundred pixels, so what a float loses is less than one
        let share = (panel.first_row as f64 / last_first.max(1) as f64) as f32;
        let thumb = Rect::from_min_size(pos2(bar.left() + 2.0, bar.top() + way * share), vec2(BAR_WIDTH - 4.0, thumb));
        let colors = colors(ui);
        ui.painter().rect_filled(bar, CornerRadius::same(6), colors.sunken);
        ui.painter().rect_filled(thumb, CornerRadius::same(4), if is_on_bar.is_some() { colors.muted } else { colors.line });
    }
}

fn paint(ui: &egui::Ui, panel: &BytesPanelState, places: &Places, font: &FontId, shown: u64, has_focus: bool)
{
    let Some(open) = &panel.open else
    {
        return;
    };
    let document = &open.file.document;
    let colors = colors(ui);
    let painter = ui.painter_at(places.area);
    let head_y = places.area.top() + HEAD_HEIGHT / 2.0;
    let text = |at: Pos2, words: String, ink: Color32| {
        painter.text(at, Align2::LEFT_CENTER, words, font.clone(), ink);
    };
    let cursor_column = panel.cursor.checked_rem(COLUMNS).unwrap_or(0);
    for column in 0..COLUMNS
    {
        let ink = if column == cursor_column { colors.text } else { colors.faint };
        text(pos2(places.hex_left(column), head_y), format!("{column:02X}"), ink);
    }
    let start = panel.first_row.saturating_mul(COLUMNS);
    let length = usize::try_from(shown.saturating_mul(COLUMNS)).unwrap_or(0);
    let bytes = document.bytes_up_to(start, length);
    let until = start.saturating_add(wide(bytes.len()));
    let letters = panel.table.as_ref().map(|(_, table)| return table.cells(&bytes));
    let changed: Vec<_> = document.changed_stretches().into_iter().filter(|stretch| return stretch.at < until && stretch.at.saturating_add(stretch.length) > start).collect();
    let is_changed = |at: u64| return changed.iter().any(|stretch| return at >= stretch.at && at < stretch.at.saturating_add(stretch.length));
    let differing: Vec<_> = open.compared.iter().flat_map(|compared| return &compared.differences).map(|difference| return &difference.first).filter(|place| return place.start < until && place.end > start).collect();
    let differs = |at: u64| return differing.iter().any(|place| return place.contains(&at));
    let has_differences = open.compared.is_some();
    let found: Vec<_> = panel.found.iter().filter(|found| return found.at < until && found.at.saturating_add(wide(found.length)) > start).collect();
    let is_found = |at: u64| return found.iter().any(|found| return at >= found.at && at < found.at.saturating_add(wide(found.length)));
    let fields: Vec<_> = match panel.templates.run.as_ref().filter(|_| return panel.side == BytesSide::Template)
    {
        Some(run) => run.fields_in(&(start..until)),
        None => {
            // What the person noted goes before what the package says about the same place.
            let noted = open.notes.iter().map(|note| return note.place());
            let known = open.fields.iter().map(place_of);
            noted.chain(known).filter(|place| return place.start < until && place.end > start).map(|place| return (place, None)).collect()
        }
    };
    let marked = panel.marked();
    for row in 0..shown
    {
        let at = start.saturating_add(row.saturating_mul(COLUMNS));
        if at > until || at == until && !panel.is_inserting && !bytes.is_empty()
        {
            break;
        }
        // cast: allow a window has a few dozen lines
        let middle = places.area.top() + HEAD_HEIGHT + ROW_HEIGHT * (row as f32 + 0.5);
        let is_cursor_row = panel.cursor.checked_div(COLUMNS) == at.checked_div(COLUMNS);
        text(pos2(places.area.left(), middle), format!("{at:0digits$X}", digits = places.digits), if is_cursor_row { colors.text } else { colors.muted });
        for column in 0..COLUMNS
        {
            let place = at.saturating_add(column);
            let index = usize::try_from(place.saturating_sub(start)).unwrap_or(usize::MAX);
            let hex = Rect::from_center_size(pos2(places.hex_left(column) + places.letter, middle), vec2(places.letter * 3.0, ROW_HEIGHT));
            let letter = Rect::from_center_size(pos2(places.text_left(column) + places.letter / 2.0, middle), vec2(places.letter, ROW_HEIGHT));
            let is_cursor = place == panel.cursor;
            let byte = bytes.get(index).copied();
            if byte.is_some()
            {
                let ground = if marked.contains(&place) { Some(colors.chosen) }
                    else if is_found(place) { Some(theme::mixed(colors.surface, colors.done, 0.3)) }
                    else if has_differences && differs(place) { Some(theme::mixed(colors.surface, colors.danger, 0.3)) }
                    else { None };
                if let Some(ground) = ground
                {
                    painter.rect_filled(hex, CornerRadius::ZERO, ground);
                    painter.rect_filled(letter, CornerRadius::ZERO, ground);
                }
                // Neighbouring fields take turns, so that one ends where the line changes its shade.
                if let Some((index, (_, color))) = fields.iter().enumerate().find(|(_, (field, _))| return field.contains(&place))
                {
                    let turn = if index.checked_rem(2) == Some(0) { colors.accent } else { colors.done };
                    let shade = color.map_or(turn, |[red, green, blue]| return Color32::from_rgb(red, green, blue));
                    painter.hline(hex.x_range(), hex.bottom() - 2.0, Stroke::new(1.5_f32, shade.gamma_multiply(0.7)));
                }
            }
            if is_cursor
            {
                let (into, other) = if panel.into == TypedInto::Hex { (hex, letter) } else { (letter, hex) };
                let ink = if has_focus { colors.accent } else { colors.muted };
                painter.rect_stroke(into, CornerRadius::same(2), Stroke::new(1.5_f32, ink), egui::StrokeKind::Inside);
                painter.rect_stroke(other, CornerRadius::same(2), Stroke::new(1.0_f32, colors.faint), egui::StrokeKind::Inside);
            }
            let Some(byte) = byte else
            {
                continue;
            };
            let ink = ink_of(ui, byte, is_changed(place));
            text(pos2(places.hex_left(column), middle), format!("{byte:02X}"), ink);
            let usual = if (0x20..0x7F).contains(&byte) { char::from(byte) } else { '\u{b7}' };
            // One cell has room for one letter, so of a longer entry the first is seen, and nothing in the rest of its bytes.
            let own = usize::try_from(place.saturating_sub(start)).ok().and_then(|index| return letters.as_ref()?.get(index).copied());
            let readable = own.map_or(usual, |text| return text.map_or('\u{b7}', |text| return text.chars().next().filter(|letter| return !letter.is_control()).unwrap_or(' ')));
            text(pos2(places.text_left(column), middle), readable.to_string(), if readable == '\u{b7}' { colors.faint } else { ink });
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;

    /// Every text that a picture has, with where it is.
    fn texts_in(shape: &egui::Shape, texts: &mut Vec<(String, Rect)>)
    {
        match shape
        {
            egui::Shape::Text(text) => texts.push((text.galley.text().to_string(), text.visual_bounding_rect())),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts_in(shape, texts)),
            _ => {}
        }
    }

    #[test]
    fn the_right_button_keeps_what_is_marked_and_marks_anew_outside_of_it()
    {
        let path = test_fixture_root("bytes-right-button").join("some.bin");
        let bytes: Vec<u8> = (0xA0..0xC0).collect();
        std::fs::write(&path, bytes).expect("the file");
        let context = egui::Context::default();
        let mut panel = BytesPanelState::default();
        panel.open(&path).expect("opened");
        let mut frame = |events: Vec<egui::Event>, panel: &mut BytesPanelState| {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 500.0)));
            let output = context.run(egui::RawInput { events, screen_rect, ..Default::default() }, |context| {
                egui::CentralPanel::default().show(context, |ui| show(ui, panel).expect("drawn"));
            });
            let mut texts = Vec::new();
            output.shapes.iter().for_each(|clipped| texts_in(&clipped.shape, &mut texts));
            return texts;
        };
        let mut press = |byte: &str, button: egui::PointerButton, panel: &mut BytesPanelState| {
            let texts = frame(Vec::new(), panel);
            let at = texts.iter().find(|(text, _)| return text == byte).unwrap_or_else(|| panic!("no {byte}")).1.center();
            let event = |pressed: bool| return egui::Event::PointerButton { pos: at, button, pressed, modifiers: egui::Modifiers::NONE };
            frame(vec![egui::Event::PointerMoved(at), event(true)], panel);
            frame(vec![event(false)], panel);
            return frame(Vec::new(), panel).into_iter().map(|(text, _)| return text).collect::<Vec<_>>();
        };
        press("A5", egui::PointerButton::Primary, &mut panel);
        assert_eq!(panel.marked(), 5..6);
        panel.go_to(3, 4);
        let texts = press("A5", egui::PointerButton::Secondary, &mut panel);
        assert_eq!(panel.marked(), 3..7);
        assert!(texts.iter().any(|text| return text == "Change it…"), "the menu is open: {texts:?}");
        // A click beside the menu closes it.
        for _ in 0..2
        {
            press("AF", egui::PointerButton::Primary, &mut panel);
        }
        assert_eq!(panel.marked(), 15..16);
        press("B8", egui::PointerButton::Secondary, &mut panel);
        assert_eq!(panel.marked(), 0x18..0x19);
    }
}
