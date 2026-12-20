//! The Saves tab: save policy, discovered slots, manual snapshots and provenance.

use eframe::egui;
use super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::{COMPACT_FIELD_WIDTH, LAUNCH_ARGS_FIELD_WIDTH, human_datetime, human_bytes};

/// The saves grid starts at 120 px; provenance lists ten records.
pub(super) const SAVES_GRID_WIDTH: f32 = 120.0;

pub(super) const PROVENANCE_LIST_LIMIT: usize = 10;

impl SanAndreasModUi
{
    /// The Saves tab: policy, discovered slots, manual snapshots and provenance.
    pub(in crate::ui) fn saves_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.horizontal(|ui| {
            ui.heading("Saves");
            if ui.button("Refresh").clicked()
            {
                self.refresh_saves();
            }
            if ui.button("Snapshot now").clicked()
            {
                self.snapshot_saves_now();
            }
            if ui
                .button("Record current saves")
                .on_hover_text("Record current saves under the selected profile (for manual launches)")
                .clicked()
            {
                self.record_saves_now();
            }
            if ui
                .button("Save editor")
                .on_hover_text("Inspect and edit every field of a compatible save")
                .clicked()
            {
                self.save_editor.open = true;
            }
        });
        let Some(policy) = &self.save_panel.policy else {
            ui.label("No save policy resolved yet.");
            return;
        };
        ui.label(format!(
            "Mode: {}   Retention: {}",
            policy.mode.label(),
            policy.retention
        ));
        ui.label(format!(
            "Save root: {}",
            policy
                .save_root
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "(not found)".to_string())
        ));
        ui.label(format!("Backup dir: {}", policy.backup_dir.display()));
        ui.collapsing("Profile save policy", |ui| {
            ui.horizontal(|ui| {
                ui.label("mode");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.save.mode)
                        .hint_text("off|snapshot|prompt"),
                );
                ui.label("retention");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.save.retention_input),
                );
            });
            ui.horizontal(|ui| {
                ui.label("save root");
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.save.root_input),
                );
            });
            ui.horizontal(|ui| {
                ui.label("backup dir");
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.save.backup_dir_input),
                );
            });
            ui.horizontal(|ui| {
                if ui.button("Save policy").clicked()
                {
                    self.save_profile_save_policy_from_ui();
                }
                if ui.button("Clear override").clicked()
                {
                    self.clear_profile_save_policy();
                }
            });
        });
        ui.separator();
        ui.strong("Save → profile");
        ui.label("Reconstruct which mod archives were near a save's timestamp (inference, not a record).");
        let mut reconstruct = false;
        ui.horizontal(|ui| {
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.save.query)
                    .hint_text("save path or file name (blank = newest)"),
            );
            reconstruct = ui.button("Reconstruct").clicked();
        });
        if reconstruct
        {
            self.reconstruct_from_save_input();
        }
        if let Some(summary) = self.summaries.reconstruction.clone()
        {
            ui.monospace(summary);
        }
        ui.separator();
        ui.heading("Snapshots");
        ui.checkbox(
            &mut self.save_panel.force_restore,
            "Allow overwriting newer saves",
        )
        .on_hover_text("Without this, restoring a snapshot refuses when the live save is newer");
        if self.save_panel.snapshots.is_empty()
        {
            ui.label("No save snapshots yet.");
        }
        else
        {
            for snapshot in self.save_panel.snapshots.clone()
            {
                ui.horizontal(|ui| {
                    ui.monospace(format!(
                        "{}  {}  {} file(s)  {}",
                        snapshot.id,
                        human_datetime(snapshot.created_unix),
                        snapshot.files,
                        human_bytes(snapshot.bytes)
                    ));
                    if ui.button("Restore").clicked()
                    {
                        self.request_restore_save_snapshot(&snapshot.id);
                    }
                });
            }
        }
        ui.separator();
        ui.separator();
        ui.heading("Save slots");
        if self.save_panel.files.is_empty()
        {
            ui.label("No matching saves found.");
        }
        else
        {
            let mut open_editor: Option<String> = None;
            egui::Grid::new("saves_grid")
                .striped(true)
                .min_col_width(SAVES_GRID_WIDTH)
                .show(ui, |ui| {
                    ui.label("Save");
                    ui.label("Slot");
                    ui.label("Bytes");
                    ui.label("Modified");
                    ui.label("Editor");
                    ui.end_row();
                    for save in &self.save_panel.files
                    {
                        ui.monospace(&save.name);
                        ui.monospace(
                            save.slot
                                .map(|slot| slot.to_string())
                                .unwrap_or_else(|| "?".to_string()),
                        );
                        ui.monospace(save.size.to_string());
                        ui.monospace(save.mtime_unix.to_string());
                        if ui.small_button("Edit").clicked()
                        {
                            open_editor = Some(save.path.clone());
                        }
                        ui.end_row();
                    }
                });
            if let Some(path) = open_editor
            {
                self.open_save_editor_for(&path);
            }
        }
        ui.separator();
        ui.heading("Provenance");
        if self.save_panel.provenance.is_empty()
        {
            ui.label("No save provenance recorded yet.");
        }
        else
        {
            for record in self.save_panel.provenance.iter().rev().take(PROVENANCE_LIST_LIMIT)
            {
                ui.monospace(record.to_string());
            }
        }
    }
}
