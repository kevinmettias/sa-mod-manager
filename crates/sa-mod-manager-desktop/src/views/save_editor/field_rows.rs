//! The Save Editor's field list: filtering, and one row per typed field (unsigned, signed or text).

use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Sense, vec2};
use super::super::super::window::{SaveEditorRow, SaveEditorState, StagedEdits};
use super::super::cards::card_frame;
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::thousands;
use super::super::scroll_fade::{end_exactly, fade_ends_on};
use super::super::switch::switch;
use super::{SAVE_EDITOR_LIST_HEIGHT, SAVE_EDITOR_ROW_HEIGHT, SAVE_EDITOR_ADDRESS_WIDTH, FieldKind, SAVE_EDITOR_VALUE_WIDTH};
use crate::capabilities::save_layout::plain_number;
use crate::theme::{self, colors};

/// A control is this much lower than its line.
const CONTROL_HEIGHT: f32 = 26.0;

/// The room between the lines.
const LINE_GAP: f32 = 1.0;

/// How much of the save's own value the button that brings it back shows.
const SHOWN_VALUE_LENGTH: usize = 24;

pub(in crate::views) fn save_editor_rows(ui: &mut egui::Ui, editor: &mut SaveEditorState)
{
    let mut signature = format!("{:?}|{}|{}", editor.block_filter, editor.only_editable, editor.search);
    if editor.only_changed
    {
        // Not with every edit: a row that goes while the user clicks and types
        // moves the next one under the pointer.
        signature.push_str(&format!("|{}", editor.edits.regrouped()));
    }
    if editor.filter_signature != signature
    {
        save_editor_refilter(editor, &signature);
    }
    let total = editor.filtered.len();
    let all = editor.loaded.as_ref().map_or(0, |loaded| return loaded.rows.len());
    let told = match (editor.only_changed, total)
    {
        (true, 0) if editor.edits.is_empty() => Some("Nothing is changed yet.".to_string()),
        (true, 0) => Some("The search and the group leave none of the changed fields.".to_string()),
        (false, 0) => Some("No field fits.".to_string()),
        _ if total == all => None,
        _ => Some(format!("{} of {} fields", thousands(total), thousands(all))),
    };
    if let Some(told) = told
    {
        ui.label(theme::muted(ui, told)).explained(&hints::save_editor::FIELD_COUNT);
    }
    let mut sought = None;
    save_editor_list(ui, "save_editor_rows", total, |ui, range| {
        for row_index in range
        {
            let Some(&index) = editor.filtered.get(row_index) else
            {
                continue;
            };
            let Some(loaded) = &editor.loaded else
            {
                continue;
            };
            if let Some(row) = loaded.rows.get(index)
            {
                let problem = editor.review.problems.get(&row.address).map(String::as_str);
                if save_editor_row(ui, row, &loaded.along(&row.address), &mut editor.edits, problem)
                {
                    sought = Some(row.address.clone());
                }
            }
        }
    });
    if let Some(address) = sought
    {
        editor.show_in_bytes(&address);
    }
}

/// A list of lines on a plate, that fills what is left of the window. Only the
/// lines in sight are drawn.
pub(super) fn save_editor_list(ui: &mut egui::Ui, id: &str, count: usize, draw: impl FnOnce(&mut egui::Ui, std::ops::Range<usize>))
{
    card_frame(ui).inner_margin(Margin::same(6)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = LINE_GAP;
        end_exactly(ui);
        let list = egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height(ui.available_height().max(SAVE_EDITOR_LIST_HEIGHT))
            .auto_shrink([false, false])
            .show_rows(ui, SAVE_EDITOR_ROW_HEIGHT, count, draw);
        fade_ends_on(ui, &list, colors(ui).surface);
    });
}

/// One line of such a list, with a ground while the pointer is on it.
pub(super) fn save_editor_line(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui))
{
    let area = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), SAVE_EDITOR_ROW_HEIGHT));
    ui.allocate_rect(area, Sense::hover());
    if ui.rect_contains_pointer(area)
    {
        let colors = colors(ui);
        ui.painter().rect_filled(area, CornerRadius::same(theme::CONTROL_CORNER), theme::mixed(colors.surface, colors.hovered, 0.55));
    }
    let builder = egui::UiBuilder::new().max_rect(area.shrink2(vec2(8.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center));
    let mut line = ui.new_child(builder);
    draw(&mut line);
}

/// What a box for a number takes: one written as it is shown as well, where egui would
/// leave the box as it was without a word.
pub(super) fn typed_number(typed: &str) -> Option<f64>
{
    return plain_number(&typed.replace('\u{2212}', "-")).parse().ok();
}

/// A number that looks like the fields for text: on their ground, and with its
/// first figure where their first letter stands.
fn number_field(ui: &mut egui::Ui, number: egui::DragValue<'_>) -> egui::Response
{
    let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_align(egui::Align::Min).with_main_justify(true);
    let size = vec2(ui.available_width(), CONTROL_HEIGHT);
    let shown = ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.spacing_mut().interact_size.y = CONTROL_HEIGHT;
        ui.spacing_mut().button_padding.x = 8.0;
        let ground = ui.visuals().extreme_bg_color;
        ui.visuals_mut().widgets.inactive.weak_bg_fill = ground;
        return ui.add(number.custom_parser(typed_number));
    });
    return shown.inner;
}

/// An address in the letters of code. The groups it lies in are quieter than its
/// own name. What is said of it is left to the list that it stands in, and has to
/// name it in full: a long one is cut off.
pub(super) fn save_editor_address(ui: &mut egui::Ui, address: &str, ink: Option<Color32>, width: f32) -> egui::Response
{
    let colors = colors(ui);
    let name_at = address.rfind('.').map_or(0, |dot| return dot.saturating_add(1));
    let (groups, name) = address.split_at(name_at);
    let format = |color: Color32| return egui::TextFormat::simple(FontId::monospace(theme::SMALL_SIZE), color);
    let mut words = egui::text::LayoutJob::default();
    words.append(groups, 0.0, format(colors.faint));
    words.append(name, 0.0, format(ink.unwrap_or(colors.text)));
    words.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let words = ui.fonts(|fonts| return fonts.layout_job(words));
    let (area, response) = ui.allocate_exact_size(vec2(width, SAVE_EDITOR_ROW_HEIGHT), Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, address));
    let top = area.center().y - words.size().y / 2.0;
    ui.painter().galley(egui::pos2(area.left(), top), words, colors.text);
    return response;
}

pub(in crate::views) fn save_editor_refilter(editor: &mut SaveEditorState, signature: &str)
{
    let needle = editor.search.trim().to_lowercase();
    let block_filter = editor.block_filter;
    let mut filtered = Vec::new();
    if let Some(loaded) = editor.loaded.as_ref()
    {
        for (index, row) in loaded.rows.iter().enumerate()
        {
            if let Some(block) = block_filter
                && row.block != block
            {
                continue;
            }
            if editor.only_editable && !row.editable
            {
                continue;
            }
            // The field being typed into stays, also while it says what it did before.
            if editor.only_changed && !editor.edits.contains(&row.address) && !editor.edits.is_open(&row.address)
            {
                continue;
            }
            if !needle.is_empty()
                && !row.address.to_lowercase().contains(&needle)
                && !row.note.to_lowercase().contains(&needle)
            {
                continue;
            }
            filtered.push(index);
        }
    }
    editor.filtered = filtered;
    editor.filter_signature = signature.to_string();
}

/// What a right click on the address of a field offers. Says whether its bytes
/// are asked for.
fn address_menu(address: &egui::Response, row: &SaveEditorRow) -> bool
{
    let mut is_asked = false;
    address.context_menu(|ui| {
        if ui.button("Show its bytes").explained(&hints::save_editor::SHOW_BYTES).clicked()
        {
            is_asked = true;
            ui.close_menu();
        }
        for (hint, words) in [(&hints::save_editor::COPY_ADDRESS, &row.address), (&hints::save_editor::COPY_VALUE, &row.value)]
        {
            if ui.button(hint.name).explained(hint.now(words.as_str())).clicked()
            {
                ui.ctx().copy_text(words.clone());
                ui.close_menu();
            }
        }
    });
    return is_asked;
}

/// `problem` is why the field does not take the value staged for it. Says whether
/// the bytes of the field are asked for.
pub(in crate::views) fn save_editor_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    along: &[&SaveEditorRow],
    edits: &mut StagedEdits,
    problem: Option<&str>,
) -> bool
{
    let mut is_asked = false;
    save_editor_line(ui, |ui| {
        // What is changed stands out in a long list.
        let ink = edits.contains(&row.address).then(|| return colors(ui).accent);
        let address = save_editor_address(ui, &row.address, ink, SAVE_EDITOR_ADDRESS_WIDTH);
        is_asked = address_menu(&address, row);
        address.explained(hints::save_editor::FIELD.named(row.address.as_str()).about(row.details.as_str()));
        let effective = edits.get(&row.address).unwrap_or(&row.value).to_string();
        if !row.editable
        {
            let words = theme::muted(ui, &effective);
            save_editor_cell(ui, SAVE_EDITOR_VALUE_WIDTH, words).explained(hints::save_editor::LOOK_ONLY.now(effective.as_str()));
            save_editor_note(ui, row);
            return;
        }
        let control = save_editor_value(&mut value_area(ui, &row.address, SAVE_EDITOR_VALUE_WIDTH), row, effective, problem.is_some());
        control.stage(row, along, edits);
        control.response.explained(control.hint.refused(problem.unwrap_or_default()));
        if let Some(problem) = problem
        {
            let color = colors(ui).danger;
            Icon::Warning.show(ui, 15.0, color).explained(hints::save_editor::VALUE_UNFIT.refused(problem));
        }
        save_editor_reset(ui, row, along, edits);
        save_editor_note(ui, row);
    });
    return is_asked;
}

/// The place of a field's control, with ids of its own. egui numbers controls
/// from the top of the list, and what is half typed or dragged would go to
/// whichever field takes a row's place when the list changes.
pub(super) fn value_area(ui: &mut egui::Ui, address: &str, width: f32) -> egui::Ui
{
    let (place, _) = ui.allocate_exact_size(egui::vec2(width, SAVE_EDITOR_ROW_HEIGHT), egui::Sense::hover());
    let builder = egui::UiBuilder::new()
        .layer_id(ui.layer_id())
        .max_rect(place)
        .layout(egui::Layout::left_to_right(egui::Align::Center))
        .style(ui.style().clone());
    let mut area = egui::Ui::new(ui.ctx().clone(), egui::Id::new(("save_editor_value_area", address)), builder);
    area.set_clip_rect(ui.clip_rect());
    return area;
}

/// A control for a value, as it was drawn in this frame.
pub(super) struct ValueControl
{
    pub(super) response: egui::Response,
    /// What it was set to in this frame.
    pub(super) typed: Option<String>,
    /// Each change is a step of its own, as with a switch. Otherwise it goes on
    /// until the control is left.
    pub(super) is_step: bool,
    /// How a control of this kind is used.
    pub(super) hint: &'static Hint,
}

impl ValueControl
{
    /// Stage what was typed for its field, and for those that go `along` with it.
    pub(super) fn stage(&self, row: &SaveEditorRow, along: &[&SaveEditorRow], edits: &mut StagedEdits)
    {
        if let Some(value) = &self.typed
        {
            if self.is_step
            {
                edits.close_step();
            }
            edits.hold(row, along, value);
        }
        let is_left = self.response.lost_focus() || self.response.drag_stopped();
        if is_left || (self.is_step && self.typed.is_some())
        {
            edits.close_step();
        }
    }
}

/// The control that changes a field, by what the field holds.
pub(super) fn save_editor_value(ui: &mut egui::Ui, row: &SaveEditorRow, effective: String, is_refused: bool) -> ValueControl
{
    let numbers = match row.kind
    {
        _ if row.text_input => None,
        FieldKind::Bool => return save_editor_flag(ui, row, &effective),
        FieldKind::U8 => Some(0..=i64::from(u8::MAX)),
        FieldKind::Bits(_, count) => Some(0..=i64::from(FieldKind::largest_of_bits(count))),
        FieldKind::U16 => Some(0..=i64::from(u16::MAX)),
        FieldKind::U32 => Some(0..=i64::from(u32::MAX)),
        FieldKind::I32 => Some(i64::from(i32::MIN)..=i64::from(i32::MAX)),
        FieldKind::F32 | FieldKind::Text => None,
    };
    if let Some((range, mut number)) = numbers.zip(effective.parse::<i64>().ok())
    {
        let response = number_field(ui, egui::DragValue::new(&mut number).range(range).speed(1.0));
        let typed = response.changed().then(|| return number.to_string());
        return ValueControl { response, typed, is_step: false, hint: &hints::save_editor::NUMBER };
    }
    let mut text = effective;
    let mut field = egui::TextEdit::singleline(&mut text)
        .id(egui::Id::new(("save_editor_value", &row.address)))
        .vertical_align(egui::Align::Center)
        .margin(Margin::symmetric(8, 3))
        .desired_width(f32::INFINITY);
    if is_refused
    {
        field = field.text_color(ui.visuals().error_fg_color);
    }
    let response = ui.add(field);
    let typed = response.changed().then_some(text);
    return ValueControl { response, typed, is_step: false, hint: &hints::save_editor::TEXT };
}

/// A switch. Every turn of it is a step of its own.
pub(super) fn save_editor_flag(ui: &mut egui::Ui, row: &SaveEditorRow, effective: &str) -> ValueControl
{
    let was_on = effective == "true" || effective == "1";
    let (area, _) = ui.allocate_exact_size(vec2(36.0, SAVE_EDITOR_ROW_HEIGHT), Sense::hover());
    let id = egui::Id::new(("save_editor_flag", &row.address));
    let response = switch(ui, area, id, was_on, &row.address);
    // In the words of the save, so that going back leaves no edit behind.
    let turned = match (row.value.as_str(), !was_on)
    {
        ("0" | "1", true) => "1",
        ("0" | "1", false) => "0",
        (_, true) => "true",
        (_, false) => "false",
    };
    let typed = response.clicked().then(|| return turned.to_string());
    return ValueControl { response, typed, is_step: true, hint: &hints::save_editor::SWITCH };
}

/// Text in a column of its own width, cut short with dots when it is longer.
pub(super) fn save_editor_cell(ui: &mut egui::Ui, width: f32, text: egui::RichText) -> egui::Response
{
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    return ui
        .allocate_ui_with_layout(egui::vec2(width, SAVE_EDITOR_ROW_HEIGHT), layout, |ui| {
            ui.set_min_width(width);
            return ui.add(egui::Label::new(text).truncate());
        })
        .inner;
}

fn save_editor_note(ui: &mut egui::Ui, row: &SaveEditorRow)
{
    if !row.note.is_empty()
    {
        ui.add(egui::Label::new(theme::muted(ui, &row.note)).truncate()).explained(hints::save_editor::MEANING.about(row.details.as_str()));
    }
}

/// The way back to the value the save has, which the button names.
fn save_editor_reset(ui: &mut egui::Ui, row: &SaveEditorRow, along: &[&SaveEditorRow], edits: &mut StagedEdits)
{
    if !edits.contains(&row.address)
    {
        return;
    }
    let label = format!("Back to {}", shown_value(&row.value));
    let said = hints::save_editor::BACK.named(label.as_str()).now(format!("The save has: {}", row.value));
    if labeled_button(ui, Icon::Undo, &label, Weight::Plain).explained(said).clicked()
    {
        edits.take_back(row, along);
    }
}

/// A value short enough for a button.
pub(super) fn shown_value(value: &str) -> String
{
    if value.is_empty()
    {
        return "nothing".to_string();
    }
    let short: String = value.chars().take(SHOWN_VALUE_LENGTH).collect();
    return if short.len() == value.len() { short } else { format!("{short}...") };
}

#[cfg(test)]
mod tests
{
    use super::super::tests::{editor_on_sample, fixture_root};
    use super::*;

    const FIELDS: [&str; 3] = ["player_info.money", "player_info.max_health", "player_info.max_armor"];

    /// Draw the list, and answer with where each text of it is.
    fn frame(context: &egui::Context, editor: &mut SaveEditorState, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)>
    {
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 700.0));
        let input = egui::RawInput { screen_rect: Some(screen_rect), events, ..egui::RawInput::default() };
        let output = context.run(input, |context| {
            egui::CentralPanel::default().show(context, |ui| return save_editor_rows(ui, editor));
        });
        let texts = output.shapes.iter().filter_map(|clipped| {
            return match &clipped.shape
            {
                egui::Shape::Text(text) => Some((text.galley.text().to_string(), text.visual_bounding_rect().center())),
                _ => None,
            };
        });
        return texts.collect();
    }

    fn place_of(texts: &[(String, egui::Pos2)], wanted: &str) -> egui::Pos2
    {
        return texts.iter().find(|(text, _)| return text == wanted).map(|(_, place)| return *place).expect("the text is drawn");
    }

    /// Click where this text is, so that what is typed next goes there.
    fn click_on(context: &egui::Context, editor: &mut SaveEditorState, wanted: &str)
    {
        let texts = frame(context, editor, Vec::new());
        let place = place_of(&texts, wanted);
        let button = |pressed: bool| {
            return egui::Event::PointerButton { pos: place, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        };
        for events in [vec![egui::Event::PointerMoved(place)], vec![button(true)], vec![button(false)], Vec::new()]
        {
            frame(context, editor, events);
        }
    }

    #[test]
    fn an_amount_typed_as_it_is_shown_is_taken()
    {
        let root = fixture_root("editor-typed-amount");
        let (mut ui, _) = editor_on_sample(&root);
        let editor = &mut ui.save_editor;
        editor.edits.change("player_info.money", Some("70".to_string()));
        editor.edits.close_step();
        editor.only_changed = true;
        let context = egui::Context::default();
        frame(&context, editor, Vec::new());
        click_on(&context, editor, "70");
        for (letter, money) in "1,250".chars().zip(["1", "1", "1", "1", "1250"])
        {
            frame(&context, editor, vec![egui::Event::Text(letter.to_string())]);
            frame(&context, editor, Vec::new());
            assert_eq!(editor.edits.get("player_info.money"), Some(money), "after {letter}");
        }
        assert_eq!(["$2,000", "\u{2212}5", "2.5", "12,5", "much"].map(typed_number), [Some(2000.0), Some(-5.0), Some(2.5), None, None]);
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_number_typed_among_the_changed_fields_stays_in_its_own_field()
    {
        let root = fixture_root("editor-changed-only");
        let (mut ui, _) = editor_on_sample(&root);
        let editor = &mut ui.save_editor;
        for (address, value) in FIELDS.into_iter().zip(["7", "151", "152"])
        {
            editor.edits.close_step();
            editor.edits.change(address, Some(value.to_string()));
        }
        editor.edits.close_step();
        editor.only_changed = true;
        let context = egui::Context::default();
        frame(&context, editor, Vec::new());
        assert_eq!(editor.filtered.len(), 3);

        // The first field gets its old number back; its row is the open one and stays.
        editor.edits.change("player_info.money", Some("70".to_string()));
        editor.edits.change("player_info.money", None);
        click_on(&context, editor, "151");
        for digit in ["4", "2"]
        {
            frame(&context, editor, vec![egui::Event::Text(digit.to_string())]);
            frame(&context, editor, Vec::new());
        }
        assert_eq!(editor.edits.get("player_info.max_health"), Some("42"));
        assert_eq!(editor.edits.get("player_info.max_armor"), Some("152"), "the field below keeps its own");
        assert_eq!(editor.filtered.len(), 3, "no row has gone while the user edits");

        // A list that does change its rows moves no cursor either.
        assert!(!editor.edits.contains("player_info.money"));
        editor.filter_signature.clear();
        frame(&context, editor, Vec::new());
        assert_eq!(editor.filtered.len(), 2);
        frame(&context, editor, vec![egui::Event::Text("0".to_string())]);
        assert_eq!(editor.edits.get("player_info.max_armor"), Some("152"));
        assert_ne!(editor.edits.get("player_info.max_health"), Some("42"), "the cursor is still in its field");

        editor.edits.undo();
        frame(&context, editor, Vec::new());
        assert_eq!(editor.edits.get("player_info.max_health"), Some("151"));
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_long_value_is_cut_for_the_button()
    {
        assert_eq!(shown_value(""), "nothing");
        assert_eq!(shown_value("1200"), "1200");
        assert_eq!(shown_value("A mission name that goes on and on"), "A mission name that goes...");
    }
}
