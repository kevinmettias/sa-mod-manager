//! The Save Editor's field list: filtering, and one row per typed field (unsigned, signed or text).

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{SaveEditorRow, SaveEditorState, StagedEdits};
use super::{SAVE_EDITOR_LIST_HEIGHT, SAVE_EDITOR_ROW_HEIGHT, SAVE_EDITOR_ADDRESS_WIDTH, FieldKind, save_editor_stage_value, SAVE_EDITOR_VALUE_WIDTH};

/// How much of the save's own value the button that brings it back shows.
const SHOWN_VALUE_LENGTH: usize = 24;

pub(in crate::ui::views) fn save_editor_rows(ui: &mut egui::Ui, editor: &mut SaveEditorState)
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
    ui.weak(match (editor.only_changed, total)
    {
        (true, 0) if editor.edits.is_empty() => "Nothing is changed yet.".to_string(),
        (true, 0) => "The search and the group leave none of the changed fields.".to_string(),
        (_, 1) => "1 field".to_string(),
        _ => format!("{total} fields"),
    });
    egui::ScrollArea::vertical()
        .id_salt("save_editor_rows")
        .max_height(ui.available_height().max(SAVE_EDITOR_LIST_HEIGHT))
        .auto_shrink([false, false])
        .show_rows(ui, SAVE_EDITOR_ROW_HEIGHT, total, |ui, range| {
            for row_index in range
            {
                let Some(&index) = editor.filtered.get(row_index) else {
                    continue;
                };
                let row = editor
                    .loaded
                    .as_ref()
                    .and_then(|loaded| loaded.rows.get(index))
                    .cloned();
                if let Some(row) = row
                {
                    let problem = editor.review.problems.get(&row.address).map(String::as_str);
                    save_editor_row(ui, &row, &mut editor.edits, problem);
                }
            }
        });
}

pub(in crate::ui::views) fn save_editor_refilter(editor: &mut SaveEditorState, signature: &str)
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

/// `problem` is why the field does not take the value staged for it.
pub(in crate::ui::views) fn save_editor_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut StagedEdits,
    problem: Option<&str>,
)
{
    ui.horizontal(|ui| {
        let mut name = egui::RichText::new(&row.address).monospace();
        if edits.contains(&row.address)
        {
            name = name.strong();
        }
        let address = save_editor_cell(ui, SAVE_EDITOR_ADDRESS_WIDTH, name);
        if !row.details.is_empty()
        {
            address.on_hover_text(&row.details);
        }
        let effective = edits.get(&row.address).unwrap_or(&row.value).to_string();
        if !row.editable
        {
            save_editor_cell(ui, SAVE_EDITOR_VALUE_WIDTH, egui::RichText::new(&effective).monospace())
                .on_hover_text(&effective);
            save_editor_note(ui, row);
            return;
        }
        let response = save_editor_value(&mut value_area(ui, &row.address), row, edits, effective, problem.is_some());
        if response.lost_focus() || response.drag_stopped()
        {
            edits.close_step();
        }
        if let Some(problem) = problem
        {
            response.on_hover_text(problem);
            ui.colored_label(ui.visuals().error_fg_color, "does not fit").on_hover_text(problem);
        }
        save_editor_reset(ui, row, edits);
        save_editor_note(ui, row);
    });
}

/// The place of a field's control, with ids of its own. egui numbers controls
/// from the top of the list, and what is half typed or dragged would go to
/// whichever field takes a row's place when the list changes.
fn value_area(ui: &mut egui::Ui, address: &str) -> egui::Ui
{
    let (place, _) = ui.allocate_exact_size(egui::vec2(SAVE_EDITOR_VALUE_WIDTH, SAVE_EDITOR_ROW_HEIGHT), egui::Sense::hover());
    let builder = egui::UiBuilder::new()
        .layer_id(ui.layer_id())
        .max_rect(place)
        .layout(egui::Layout::left_to_right(egui::Align::Center))
        .style(ui.style().clone());
    let mut area = egui::Ui::new(ui.ctx().clone(), egui::Id::new(("save_editor_value_area", address)), builder);
    area.set_clip_rect(ui.clip_rect());
    return area;
}

/// The control that changes a field, by what the field holds.
fn save_editor_value(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut StagedEdits,
    effective: String,
    is_refused: bool,
) -> egui::Response
{
    let numbers = match row.kind
    {
        _ if row.text_input => None,
        FieldKind::Bool => return save_editor_flag(ui, row, edits, &effective),
        FieldKind::U8 => Some(0..=i64::from(u8::MAX)),
        FieldKind::U16 => Some(0..=i64::from(u16::MAX)),
        FieldKind::U32 => Some(0..=i64::from(u32::MAX)),
        FieldKind::I32 => Some(i64::from(i32::MIN)..=i64::from(i32::MAX)),
        FieldKind::F32 | FieldKind::Text => None,
    };
    if let Some((range, mut number)) = numbers.zip(effective.parse::<i64>().ok())
    {
        let response = ui.add(egui::DragValue::new(&mut number).range(range).speed(1.0));
        if response.changed()
        {
            save_editor_stage_value(edits, row, &number.to_string());
        }
        return response;
    }
    let mut text = effective;
    let mut field = egui::TextEdit::singleline(&mut text)
        .id(egui::Id::new(("save_editor_value", &row.address)))
        .desired_width(f32::INFINITY);
    if is_refused
    {
        field = field.text_color(ui.visuals().error_fg_color);
    }
    let response = ui.add(field);
    if response.changed()
    {
        save_editor_stage_value(edits, row, &text);
    }
    return response;
}

/// A box to tick. Every tick is a step of its own.
fn save_editor_flag(ui: &mut egui::Ui, row: &SaveEditorRow, edits: &mut StagedEdits, effective: &str) -> egui::Response
{
    let mut flag = effective == "true" || effective == "1";
    let response = ui.checkbox(&mut flag, "");
    if response.changed()
    {
        // In the words of the save, so that going back leaves no edit behind.
        let value = match (row.value.as_str(), flag)
        {
            ("0" | "1", true) => "1",
            ("0" | "1", false) => "0",
            (_, true) => "true",
            (_, false) => "false",
        };
        edits.close_step();
        save_editor_stage_value(edits, row, value);
        edits.close_step();
    }
    return response;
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
        ui.add(egui::Label::new(egui::RichText::new(&row.note).weak()).truncate()).on_hover_text(&row.details);
    }
}

/// The way back to the value the save has, which the button names.
fn save_editor_reset(ui: &mut egui::Ui, row: &SaveEditorRow, edits: &mut StagedEdits)
{
    if !edits.contains(&row.address)
    {
        return;
    }
    let label = format!("back to {}", shown_value(&row.value));
    if ui.small_button(label).on_hover_text(format!("The save has: {}", row.value)).clicked()
    {
        edits.close_step();
        edits.change(&row.address, None);
        edits.close_step();
    }
}

/// A value short enough for a button.
fn shown_value(value: &str) -> String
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
        let texts = frame(&context, editor, Vec::new());
        let place = place_of(&texts, "151");
        let button = |pressed: bool| {
            return egui::Event::PointerButton { pos: place, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        };
        frame(&context, editor, vec![egui::Event::PointerMoved(place)]);
        frame(&context, editor, vec![button(true)]);
        frame(&context, editor, vec![button(false)]);
        frame(&context, editor, Vec::new());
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
