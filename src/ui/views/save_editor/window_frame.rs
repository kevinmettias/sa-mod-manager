//! The Save Editor window itself: its frame, the top bar with the loaded save, and the status line.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::ROW_HEIGHT;
use super::super::super::san_andreas_mod_ui::{SaveEditorState, SaveEditorTab};
use super::super::state_marks::state_color;
use super::{SaveEditorAction, SAVE_EDITOR_WIDTH, SAVE_EDITOR_HEIGHT, save_editor_controls, save_editor_staged, save_editor_new_address, save_editor_preset, save_editor_rows, save_editor_raw_tab, SAVE_EDITOR_PATH_WIDTH};
use crate::capabilities::world_map::MarkerState;

pub(in crate::ui::views) fn save_editor_draw_window(
    ctx: &egui::Context,
    editor: &mut SaveEditorState,
    open_window: &mut bool,
    action: &mut Option<SaveEditorAction>,
)
{
    egui::Window::new("Save Editor")
        .id(egui::Id::new("save_editor_window"))
        .open(open_window)
        .resizable(true)
        .default_size([SAVE_EDITOR_WIDTH, SAVE_EDITOR_HEIGHT])
        .show(ctx, |ui| {
            save_editor_top_bar(ui, editor, action);
            if action.is_some()
            {
                return;
            }
            save_editor_status(ui, editor);
            if editor.loaded.is_none()
            {
                ui.label("Open a save file to inspect and edit its blocks and fields.");
                return;
            }
            ui.horizontal(|ui| {
                if ui.selectable_label(editor.tab == SaveEditorTab::Fields, "Fields").clicked()
                {
                    editor.tab = SaveEditorTab::Fields;
                }
                if ui.selectable_label(editor.tab == SaveEditorTab::Raw, "Raw").clicked()
                {
                    editor.tab = SaveEditorTab::Raw;
                }
            });
            if editor.tab == SaveEditorTab::Raw
            {
                save_editor_raw_tab(ui, editor);
                return;
            }
            save_editor_controls(ui, editor, action);
            save_editor_staged(ui, editor);
            save_editor_new_address(ui, editor, action);
            save_editor_preset(ui, editor, action);
            save_editor_rows(ui, editor);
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
            egui::TextEdit::singleline(&mut editor.path_input).hint_text("save file path"),
        );
        if ui.button("Open").clicked()
        {
            *action = Some(SaveEditorAction::Open(editor.path_input.trim().to_string()));
        }
        if ui.button("Choose...").clicked()
            && let Some(path) = rfd::FileDialog::new().set_title("Select a save file").pick_file()
        {
            *action = Some(SaveEditorAction::Open(path.display().to_string()));
        }
    });
    if let Some(loaded) = editor.loaded.as_ref()
    {
        ui.add(egui::Label::new(&loaded.summary).wrap());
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
