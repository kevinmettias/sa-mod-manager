//! The Save Editor window itself: its frame, the top bar with the loaded save, and the status line.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::ROW_HEIGHT;
use super::super::super::san_andreas_mod_ui::{SaveEditorState, SaveEditorTab};
use super::{SaveEditorAction, SAVE_EDITOR_WIDTH, SAVE_EDITOR_HEIGHT, save_editor_controls, save_editor_staged, save_editor_new_address, save_editor_preset, save_editor_rows, save_editor_raw_tab, SAVE_EDITOR_PATH_WIDTH, SAVE_EDITOR_ERROR_RED, SAVE_EDITOR_CHANNEL_MIN, SAVE_EDITOR_OK_GREEN};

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
    });
    if let Some(loaded) = editor.loaded.as_ref()
    {
        ui.monospace(&loaded.summary);
        if !loaded.regions.is_empty()
        {
            ui.collapsing(format!("Regions ({})", loaded.regions.len()), |ui| {
                for region in &loaded.regions
                {
                    ui.monospace(region);
                }
            });
        }
        if let Some(package) = &loaded.package
        {
            ui.monospace(format!("format: {}", package.format));
            if let Some(checksum) = &package.checksum
            {
                ui.monospace(format!("checksum: {checksum}"));
            }
        }
        if !loaded.notes.is_empty()
        {
            ui.collapsing("Parser notes", |ui| {
                for note in &loaded.notes
                {
                    ui.monospace(note);
                }
            });
        }
    }
}

pub(in crate::ui::views) fn save_editor_status(ui: &mut egui::Ui, editor: &SaveEditorState)
{
    if let Some(error) = &editor.error
    {
        let color = egui::Color32::from_rgb(
            SAVE_EDITOR_ERROR_RED,
            SAVE_EDITOR_CHANNEL_MIN,
            SAVE_EDITOR_CHANNEL_MIN,
        );
        ui.colored_label(color, error);
    }
    if let Some(message) = &editor.message
    {
        let color = egui::Color32::from_rgb(
            SAVE_EDITOR_CHANNEL_MIN,
            SAVE_EDITOR_OK_GREEN,
            SAVE_EDITOR_CHANNEL_MIN,
        );
        ui.colored_label(color, message);
    }
}
