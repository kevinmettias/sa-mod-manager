//! The Save Editor window itself: its frame, the top bar with the loaded save, and the status line.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::ROW_HEIGHT;
use super::super::super::san_andreas_mod_ui::{SaveEditorState, SaveEditorTab};
use super::super::state_marks::state_color;
use super::compare_tab::save_editor_compare_tab;
use super::save_bar::{changes, save_editor_save_bar};
use super::{SaveEditorAction, SAVE_EDITOR_WIDTH, SAVE_EDITOR_HEIGHT, save_editor_controls, save_editor_new_address, save_editor_preset, save_editor_rows, save_editor_raw_tab, SAVE_EDITOR_PATH_WIDTH};
use crate::capabilities::world_map::MarkerState;

/// Names the window, and with it the layer it is drawn in.
pub(super) fn window_id() -> egui::Id
{
    return egui::Id::new("save_editor_window");
}

pub(in crate::ui::views) fn save_editor_draw_window(
    ctx: &egui::Context,
    editor: &mut SaveEditorState,
    open_window: &mut bool,
    action: &mut Option<SaveEditorAction>,
)
{
    egui::Window::new("Save Editor")
        .id(window_id())
        .open(open_window)
        .resizable(true)
        .default_size([SAVE_EDITOR_WIDTH, SAVE_EDITOR_HEIGHT])
        .show(ctx, |ui| {
            save_editor_top_bar(ui, editor, action);
            waiting_save(ui, editor, action);
            save_editor_save_bar(ui, editor, action);
            save_editor_status(ui, editor);
            if editor.loaded.is_none()
            {
                ui.label("Open a save file to inspect and edit its blocks and fields.");
                return;
            }
            ui.separator();
            ui.horizontal(|ui| {
                for (tab, name) in
                    [(SaveEditorTab::Fields, "Fields"), (SaveEditorTab::Compare, "Compare"), (SaveEditorTab::Raw, "Raw")]
                {
                    if ui.selectable_label(editor.tab == tab, name).clicked()
                    {
                        editor.tab = tab;
                    }
                }
            });
            match editor.tab
            {
                SaveEditorTab::Raw => save_editor_raw_tab(ui, editor),
                SaveEditorTab::Compare => save_editor_compare_tab(ui, editor, action),
                SaveEditorTab::Fields =>
                {
                    save_editor_preset(ui, editor, action);
                    save_editor_new_address(ui, editor, action);
                    save_editor_controls(ui, editor);
                    save_editor_rows(ui, editor);
                }
            }
        });
}

pub(in crate::ui::views) fn save_editor_top_bar(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    ui.horizontal(|ui| {
        ui.label("Save file");
        ui.add_sized(
            [SAVE_EDITOR_PATH_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.path_input).hint_text("path of a save file"),
        );
        let typed = editor.path_input.trim();
        if ui.add_enabled(!typed.is_empty(), egui::Button::new("Open")).clicked()
        {
            *action = Some(SaveEditorAction::Open(typed.into()));
        }
        if ui.button("Choose...").clicked()
            && let Some(path) = rfd::FileDialog::new().set_title("Select a save file").pick_file()
        {
            *action = Some(SaveEditorAction::Open(path));
        }
    });
    if let Some(loaded) = editor.loaded.as_ref()
    {
        ui.horizontal_wrapped(|ui| {
            ui.label("Editing");
            ui.strong(loaded.place.describe());
        });
        ui.add(egui::Label::new(egui::RichText::new(&loaded.summary).weak()).wrap());
        if let Some(warning) = &loaded.warning
        {
            ui.add(egui::Label::new(egui::RichText::new(warning).color(ui.visuals().warn_fg_color)).wrap());
        }
        if !loaded.regions.is_empty()
        {
            ui.collapsing(format!("Regions ({})", loaded.regions.len()), |ui| {
                note_list(ui, "save_editor_regions", &loaded.regions);
            });
        }
        if !loaded.notes.is_empty()
        {
            ui.collapsing(format!("Parser notes ({})", loaded.notes.len()), |ui| {
                note_list(ui, "save_editor_notes", &loaded.notes);
            });
        }
    }
}

/// Edits that are not written are never dropped without asking.
fn waiting_save(ui: &mut egui::Ui, editor: &mut SaveEditorState, action: &mut Option<SaveEditorAction>)
{
    let Some(waiting) = &editor.waiting else
    {
        return;
    };
    // With all of them taken back it still asks: they can be done again.
    let count = editor.edits.len();
    let place = waiting.place.describe();
    let (question, answer) = match count
    {
        0 => (format!("No edit is left to save. Open {place}?"), "Open"),
        _ => (format!("{} not saved yet. Drop them and open {place}? It also opens once they are saved.", changes(count)), "Drop them and open"),
    };
    let mut keeps_editing = false;
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(ui.visuals().warn_fg_color, question);
        if ui.button(answer).clicked()
        {
            *action = Some(SaveEditorAction::OpenWaiting);
        }
        keeps_editing = ui.button("Keep editing").clicked();
    });
    if keeps_editing
    {
        editor.waiting = None;
    }
}

pub(in crate::ui::views) fn save_editor_status(ui: &mut egui::Ui, editor: &SaveEditorState)
{
    if let Some(error) = &editor.error
    {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    if let Some(message) = &editor.message
    {
        ui.colored_label(state_color(MarkerState::Done), message);
    }
}

/// Lines that wrap inside a list of their own height, so a save with many
/// regions leaves room for its fields.
fn note_list(ui: &mut egui::Ui, id: &str, lines: &[String])
{
    egui::ScrollArea::vertical().id_salt(id).max_height(160.0).show(ui, |ui| {
        for line in lines
        {
            ui.add(egui::Label::new(egui::RichText::new(line).monospace()).wrap());
        }
    });
}
