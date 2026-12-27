//! The Saves tab: the save the other panels follow, the discovered saves,
//! snapshots, the backup policy and what is known about older saves.

use eframe::egui;
use super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi, SavePlace,
};
use crate::workspace::SetRevisionSaves;
use std::path::{Path, PathBuf};
use super::{CARD_VERTICAL_GAP, COMPACT_FIELD_WIDTH, LAUNCH_ARGS_FIELD_WIDTH, human_datetime, human_bytes};
use super::super::state::UiTab;

pub(super) const PROVENANCE_LIST_LIMIT: usize = 10;

/// The save list scrolls on its own once it is this tall.
const SAVE_LIST_HEIGHT: f32 = 320.0;

/// The snapshot list scrolls on its own once it is this tall.
const SNAPSHOT_LIST_HEIGHT: f32 = 200.0;

/// What the user clicked beside a save, applied after the list is drawn.
enum SaveAction
{
    Edit { place: SavePlace, shown: PathBuf },
    Show { place: SavePlace, tab: UiTab },
    /// Have the save set go on from this revision again.
    GoBack { set: String, revision: String },
}

/// The buttons beside a save. An old revision has no Edit: a session goes on
/// from the active one.
fn save_buttons(ui: &mut egui::Ui, place: &SavePlace, shown: &Path, can_edit: bool) -> Option<SaveAction>
{
    let mut action = None;
    ui.horizontal(|ui| {
        if can_edit && ui.small_button("Edit").on_hover_text("Open it in the save editor").clicked()
        {
            action = Some(SaveAction::Edit { place: place.clone(), shown: shown.to_path_buf() });
        }
        for (label, hint, tab) in [
            ("Checklist", "What this save has left to do", UiTab::Completion),
            ("Map", "Show this save on the map", UiTab::Map),
        ]
        {
            if ui.small_button(label).on_hover_text(hint).clicked()
            {
                action = Some(SaveAction::Show { place: place.clone(), tab });
            }
        }
    });
    return action;
}

/// One revision of a save set as rows of the grid.
fn revision_rows(ui: &mut egui::Ui, revision: &SetRevisionSaves) -> Option<SaveAction>
{
    let mut action = None;
    for save in &revision.saves
    {
        let place = SavePlace::InSet(save.save.clone());
        ui.horizontal(|ui| {
            action = save_buttons(ui, &place, &place.path(), revision.is_active).or(action.take());
            if !revision.is_active
                && ui
                    .small_button("Go back to it")
                    .on_hover_text("The next launch goes on from this revision. The newer ones stay in the list")
                    .clicked()
            {
                action = Some(SaveAction::GoBack { set: save.save.set.clone(), revision: revision.id.clone() });
            }
        });
        ui.label(human_datetime(if save.written_unix == 0 { revision.captured_unix } else { save.written_unix }));
        ui.label(human_bytes(save.bytes));
        ui.monospace(save.save.file_name());
        ui.label(&revision.reason).on_hover_text(format!(
            "Revision {}, stored {}",
            revision.id,
            human_datetime(revision.captured_unix)
        ));
        ui.end_row();
    }
    return action;
}

fn revision_grid<'a>(
    ui: &mut egui::Ui,
    id: &str,
    revisions: impl Iterator<Item = &'a SetRevisionSaves>,
) -> Option<SaveAction>
{
    let mut action = None;
    egui::ScrollArea::both().id_salt(id).max_height(SAVE_LIST_HEIGHT).show(ui, |ui| {
        egui::Grid::new(id).striped(true).num_columns(5).show(ui, |ui| {
            for title in ["", "Saved", "Size", "File", "Kept because"]
            {
                ui.weak(title);
            }
            ui.end_row();
            for revision in revisions
            {
                action = revision_rows(ui, revision).or(action.take());
            }
        });
    });
    return action;
}

impl SanAndreasModUi
{
    /// The Saves tab: the followed save, discovered slots, snapshots and policy.
    pub(in crate::ui) fn saves_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Saves");
            if ui.button("Refresh").clicked()
            {
                self.refresh_saves();
            }
            if ui.button("Snapshot now").on_hover_text("Copy the current saves to the backup folder").clicked()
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
        if self.package_notice(ui)
        {
            return;
        }
        self.followed_save(ui);
        ui.separator();
        self.set_saves_list(ui);
        self.save_slots(ui);
        ui.separator();
        self.save_snapshots(ui);
        ui.separator();
        ui.collapsing("Backup policy and save folder", |ui| self.save_policy(ui));
        ui.collapsing("Which mods was a save made with?", |ui| self.save_reconstruction(ui));
        ui.collapsing(format!("Recorded saves ({})", self.save_panel.provenance.len()), |ui| {
            self.save_provenance(ui);
        });
    }

    /// The save the Completion and Map tabs follow.
    fn followed_save(&mut self, ui: &mut egui::Ui)
    {
        ui.add_space(CARD_VERTICAL_GAP);
        match &self.save_panel.newest
        {
            Some(Ok(save)) =>
            {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Completion and Map follow");
                    ui.strong(save.file_name()).on_hover_text(save.path.display().to_string());
                    ui.weak(format!("({})", save.origin));
                });
            }
            Some(Err(message)) =>
            {
                ui.colored_label(ui.visuals().warn_fg_color, message);
            }
            None => {}
        }
        if let Some(root) = self.save_panel.policy.as_ref().and_then(|policy| return policy.save_root.as_ref())
        {
            ui.weak(format!("Save folder: {}", root.display()));
        }
    }

    /// The saves of the profile's save set: the ones its next session begins
    /// from, and the ones before them.
    fn set_saves_list(&mut self, ui: &mut egui::Ui)
    {
        let action = match &self.save_panel.set
        {
            None | Some(Ok(None)) => return,
            Some(Err(reason)) =>
            {
                ui.strong("Saves of this profile");
                ui.colored_label(ui.visuals().warn_fg_color, format!("The save set could not be read: {reason}"));
                None
            }
            Some(Ok(Some(history))) =>
            {
                ui.strong(format!("Saves of this profile (save set `{}`)", history.set))
                    .on_hover_text("The next launch of this profile puts these in the game's folder");
                let mut action = None;
                match history.active()
                {
                    Some(active) => action = revision_grid(ui, "set_saves", std::iter::once(active)),
                    None =>
                    {
                        ui.label("Nothing was saved in it yet.");
                    }
                }
                let earlier = history.others().count();
                if earlier > 0
                {
                    ui.collapsing(format!("Kept from before ({earlier})"), |ui| {
                        action = revision_grid(ui, "set_history", history.others()).or(action.take());
                    });
                }
                action
            }
        };
        ui.separator();
        self.apply_save_action(action);
    }

    fn apply_save_action(&mut self, action: Option<SaveAction>)
    {
        match action
        {
            None => {}
            Some(SaveAction::Edit { place, shown }) => self.open_save_editor_for(&place, &shown),
            Some(SaveAction::GoBack { set, revision }) => self.go_back_to_revision(&set, &revision),
            Some(SaveAction::Show { place, tab }) =>
            {
                self.save_source.pick(place);
                self.tab = tab;
            }
        }
    }

    fn save_slots(&mut self, ui: &mut egui::Ui)
    {
        if let Some(reason) = &self.save_panel.files_error
        {
            ui.strong("Saves in the game's folder");
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("The saves could not be listed: {reason}"),
            );
            return;
        }
        ui.strong(format!("Saves in the game's folder ({})", self.save_panel.files.len()));
        if self.save_panel.files.is_empty()
        {
            ui.label("No save of this game was found there.");
            return;
        }
        let mut action = None;
        egui::ScrollArea::both().id_salt("save_slots").max_height(SAVE_LIST_HEIGHT).show(ui, |ui| {
            egui::Grid::new("saves_grid").striped(true).num_columns(5).show(ui, |ui| {
                for title in ["", "Saved", "Slot", "Size", "File"]
                {
                    ui.weak(title);
                }
                ui.end_row();
                for save in &self.save_panel.files
                {
                    let path = PathBuf::from(&save.path);
                    action = save_buttons(ui, &SavePlace::File(path.clone()), &path, true).or(action.take());
                    ui.label(human_datetime(save.mtime_unix));
                    ui.label(save.slot.map(|slot| return slot.to_string()).unwrap_or_default());
                    ui.label(human_bytes(save.size));
                    ui.monospace(&save.name);
                    ui.end_row();
                }
            });
        });
        self.apply_save_action(action);
    }

    fn save_snapshots(&mut self, ui: &mut egui::Ui)
    {
        ui.strong(format!("Snapshots ({})", self.save_panel.snapshots.len()));
        if self.save_panel.snapshots.is_empty()
        {
            ui.label("No save snapshots yet.");
            return;
        }
        ui.checkbox(
            &mut self.save_panel.force_restore,
            "Allow overwriting newer saves",
        )
        .on_hover_text("Without this, restoring a snapshot refuses when the live save is newer");
        let mut restored = None;
        egui::ScrollArea::both().id_salt("save_snapshots").max_height(SNAPSHOT_LIST_HEIGHT).show(ui, |ui| {
            egui::Grid::new("snapshots_grid").striped(true).num_columns(5).show(ui, |ui| {
                for snapshot in &self.save_panel.snapshots
                {
                    if ui.small_button("Restore").clicked()
                    {
                        restored = Some(snapshot.id.clone());
                    }
                    ui.label(human_datetime(snapshot.created_unix));
                    ui.label(format!("{} file(s)", snapshot.files));
                    ui.label(human_bytes(snapshot.bytes));
                    ui.monospace(&snapshot.id);
                    ui.end_row();
                }
            });
        });
        if let Some(snapshot) = restored
        {
            self.request_restore_save_snapshot(&snapshot);
        }
    }

    fn save_policy(&mut self, ui: &mut egui::Ui)
    {
        egui::Grid::new("save_policy_grid").num_columns(2).show(ui, |ui| {
            ui.label("Before each launch");
            ui.add_sized(
                [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.save.mode).hint_text("off|snapshot|prompt"),
            );
            ui.end_row();
            ui.label("Snapshots to keep");
            ui.add_sized(
                [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.save.retention_input),
            );
            ui.end_row();
            ui.label("Save folder");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.save.root_input),
            );
            ui.end_row();
            ui.label("Backup folder");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.save.backup_dir_input),
            );
            ui.end_row();
        });
        ui.horizontal(|ui| {
            if ui.button("Save policy").on_hover_text("Store these four for the selected profile").clicked()
            {
                self.save_profile_save_policy_from_ui();
            }
            if ui.button("Clear override").on_hover_text("Use the settings' own policy again").clicked()
            {
                self.clear_profile_save_policy();
            }
        });
    }

    fn save_reconstruction(&mut self, ui: &mut egui::Ui)
    {
        ui.label("Finds the mod archives that were near a save's date. This is a guess, not a record.");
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
        if let Some(summary) = &self.summaries.reconstruction
        {
            ui.monospace(summary);
        }
    }

    fn save_provenance(&self, ui: &mut egui::Ui)
    {
        if self.save_panel.provenance.is_empty()
        {
            ui.label("No save was recorded yet.");
            return;
        }
        for record in self.save_panel.provenance.iter().rev().take(PROVENANCE_LIST_LIMIT)
        {
            ui.label(provenance_line(record)).on_hover_text(record.to_string());
        }
    }
}

/// One line of the save history in words; the whole record is its hover text.
fn provenance_line(record: &serde_json::Value) -> String
{
    let text = |key: &str| return record.get(key).and_then(serde_json::Value::as_str).unwrap_or_default();
    let what = match text("kind")
    {
        "snapshot" => "Snapshot taken",
        "observed" => "Save changed during a run",
        "recorded" => "Save recorded",
        "restore-started" => "Restore started",
        "restored" => "Snapshot restored",
        _ => return record.to_string(),
    };
    let mut line = ["created_unix", "restored_unix", "recorded_unix", "mtime_unix"]
        .iter()
        .find_map(|key| return record.get(key).and_then(serde_json::Value::as_u64))
        .map(|time| return format!("{}  ", human_datetime(time)))
        .unwrap_or_default();
    line.push_str(what);
    let name = if text("save").is_empty() { text("snapshot") } else { text("save") };
    if !name.is_empty()
    {
        line.push_str(&format!(": {name}"));
    }
    if !text("profile").is_empty()
    {
        line.push_str(&format!(", profile {}", text("profile")));
    }
    return line;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_save_history_reads_as_sentences()
    {
        let line = provenance_line(&serde_json::json!({
            "version": 1, "kind": "snapshot", "created_unix": 86_400, "snapshot": "save-a-1", "profile": "a",
        }));
        assert!(line.starts_with("1970-01-02 00:00:00"), "{line}");
        assert!(line.ends_with("Snapshot taken: save-a-1, profile a"), "{line}");
        let line = provenance_line(&serde_json::json!({ "kind": "observed", "save": "slot1" }));
        assert_eq!(line, "Save changed during a run: slot1");
        let unknown = serde_json::json!({ "kind": "later", "save": "slot1" });
        assert_eq!(provenance_line(&unknown), unknown.to_string(), "an unknown record is shown whole");
    }
}
