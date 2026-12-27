//! Writing the staged edits, and what the editor shows after it.

use super::super::super::san_andreas_mod_ui::{SanAndreasModUi, SaveEditorLoaded, SavePlace};
use super::edit_save;
use crate::cli::saves::layout_edit::{LayoutPatchOptions, LayoutPatchRequest, edit_layout_save};
use crate::cli::saves::running_session::refuse_running_save;
use crate::prelude::AppError;
use crate::workspace::SetSave;
use crate::workspace::save_write::OpenedSave;
use std::path::{Path, PathBuf};

/// Edits that are on disk now.
struct Written
{
    summary: String,
    place: SavePlace,
}

impl SanAndreasModUi
{
    /// Write the staged edits: into the opened save, or into the new file
    /// `output`. The save that waited for that is opened next.
    pub(super) fn save_editor_apply(&mut self, output: Option<&PathBuf>)
    {
        let Some(loaded) = self.save_editor.loaded.as_ref() else {
            self.save_editor.error = Some("no save is loaded".to_string());
            return;
        };
        if self.save_editor.edits.is_empty()
        {
            self.save_editor.error = Some("no edits are staged".to_string());
            return;
        }
        let edits: Vec<(String, String)> =
            self.save_editor.edits.iter().map(|(address, value)| return (address.to_string(), value.to_string())).collect();
        let (opened, source) = (loaded.place.clone(), loaded.path.clone());
        match written(loaded, &edits, output, &self.game_root())
        {
            Ok(Written { summary, place }) =>
            {
                if self.save_source.picked() == Some(&opened) && output.is_none()
                {
                    // The panels go on with the save as it is now.
                    self.save_source.pick(place.clone());
                }
                self.save_editor_go_on(summary, place, &source);
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }

    /// Open the save that waits for the edits to be written, or else the one
    /// they were written to.
    fn save_editor_go_on(&mut self, summary: String, place: SavePlace, source: &Path)
    {
        let mut refusal = None;
        if let Some(waiting) = self.save_editor.waiting.take()
        {
            if self.save_editor_load(waiting.place, waiting.shown)
            {
                let opened = self.save_editor.message.take().unwrap_or_default();
                self.save_editor.message = Some(format!("{summary}; {opened}"));
                return;
            }
            refusal = self.save_editor.error.take();
        }
        let name = place.path();
        let shown = match (&place, name.file_name())
        {
            (SavePlace::InSet(_), Some(name)) => source.with_file_name(name),
            _ => name,
        };
        let is_open = self.save_editor_load(place, shown);
        if is_open
        {
            self.save_editor.error = refusal;
        }
        self.save_editor.message = Some(summary);
    }
}

fn written(
    loaded: &SaveEditorLoaded,
    edits: &[(String, String)],
    output: Option<&PathBuf>,
    game_root: &Path,
) -> Result<Written, AppError>
{
    let source = loaded.path.as_path();
    let in_set = match &loaded.place
    {
        SavePlace::File(_) => None,
        SavePlace::InSet(save) => Some(save),
    };
    // A save set refuses by itself while it is played.
    if in_set.is_none() || output.is_some()
    {
        refuse_running_save(game_root, output.map_or(source, PathBuf::as_path))?;
    }
    if let Some(package) = &loaded.package
    {
        let report = edit_layout_save(&LayoutPatchRequest {
            opened: OpenedSave { path: source, bytes: &package.original, in_set },
            route: &package.route,
            edits,
            marks: &[],
            options: LayoutPatchOptions { output: output.cloned(), backup_dir: None },
        })?;
        return Ok(Written {
            summary: summary(report.changes.len(), &report.output, report.backup.as_deref(), report.checksum_ok),
            place: written_place(report.in_set, &report.output),
        });
    }
    let Some(save) = &loaded.save else
    {
        return Err(AppError::Usage("no save is loaded".to_string()));
    };
    let opened = OpenedSave { in_set, ..save.opened(source) };
    let report = edit_save(&save.codec, opened, output.map(PathBuf::as_path), None, edits)?;
    return Ok(Written {
        summary: summary(report.changes.len(), &report.output, report.backup.as_deref(), report.checksum_ok),
        place: written_place(report.in_set, &report.output),
    });
}

fn summary(changes: usize, output: &str, backup: Option<&str>, checksum_ok: bool) -> String
{
    return format!(
        "wrote {changes} change(s) to {output}; backup {}; checksum {}",
        backup.unwrap_or("(none)"),
        if checksum_ok { "ok" } else { "mismatch" }
    );
}

/// Where an edit went: the set the save is in, or the file.
fn written_place(in_set: Option<SetSave>, output: &str) -> SavePlace
{
    return in_set.map_or_else(|| return SavePlace::File(PathBuf::from(output)), SavePlace::InSet);
}

#[cfg(test)]
mod tests
{
    use super::super::SaveEditorAction;
    use super::super::tests::{editor_on_sample, fixture_root};
    use super::*;

    fn place(ui: &SanAndreasModUi) -> Option<SavePlace>
    {
        return ui.save_editor.loaded.as_ref().map(|loaded| return loaded.place.clone());
    }

    #[test]
    fn another_save_opens_over_staged_edits_only_when_the_user_says_so()
    {
        let root = fixture_root("editor-waiting");
        let (mut ui, first) = editor_on_sample(&root);
        let second = root.join("GTASAsf2.b");
        std::fs::copy(&first, &second).expect("copy the sample");
        ui.save_editor_stage_address("player_info.money", "7");

        ui.save_editor_handle_action(Some(SaveEditorAction::Open(second.clone())));
        assert_eq!(place(&ui), Some(SavePlace::File(first.clone())));
        assert_eq!(ui.save_editor.edits.len(), 1);

        // Taking the last edit back answers nothing: it can be done again.
        ui.save_editor_handle_action(Some(SaveEditorAction::Undo));
        let context = eframe::egui::Context::default();
        let _ = context.run(eframe::egui::RawInput::default(), |context| return ui.save_editor_window(context));
        assert_eq!(place(&ui), Some(SavePlace::File(first)));
        assert!(ui.save_editor.waiting.is_some());
        ui.save_editor_handle_action(Some(SaveEditorAction::Redo));
        assert_eq!(ui.save_editor.edits.get("player_info.money"), Some("7"));

        ui.save_editor_handle_action(Some(SaveEditorAction::OpenWaiting));
        assert_eq!(place(&ui), Some(SavePlace::File(second)));
        assert!(ui.save_editor.edits.is_empty() && ui.save_editor.waiting.is_none());
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_save_that_waits_opens_once_the_edits_are_written()
    {
        let root = fixture_root("editor-waiting-saved");
        let (mut ui, first) = editor_on_sample(&root);
        let second = root.join("GTASAsf2.b");
        std::fs::copy(&first, &second).expect("copy the sample");
        ui.save_editor_stage_address("player_info.money", "7");
        ui.save_editor_handle_action(Some(SaveEditorAction::Open(second.clone())));
        ui.save_editor_handle_action(Some(SaveEditorAction::Apply));
        assert_eq!(place(&ui), Some(SavePlace::File(second)), "{:?}", ui.save_editor.error);
        assert!(ui.save_editor.message.clone().unwrap_or_default().contains("wrote 1 change(s)"));

        // One that cannot be read leaves the written save open, and says why.
        ui.save_editor_handle_action(Some(SaveEditorAction::Open(first.clone())));
        assert_eq!(money(&ui).as_deref(), Some("7"), "the first save has the edit");
        ui.save_editor_stage_address("player_info.money", "8");
        ui.save_editor_handle_action(Some(SaveEditorAction::Open(root.join("gone.b"))));
        ui.save_editor_handle_action(Some(SaveEditorAction::Apply));
        assert_eq!(place(&ui), Some(SavePlace::File(first)));
        assert_eq!(money(&ui).as_deref(), Some("8"));
        assert!(ui.save_editor.error.clone().unwrap_or_default().contains("gone.b"), "{:?}", ui.save_editor.error);
        assert!(ui.save_editor.waiting.is_none() && ui.save_editor.edits.is_empty());
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn money(ui: &SanAndreasModUi) -> Option<String>
    {
        let loaded = ui.save_editor.loaded.as_ref()?;
        return loaded.row("player_info.money").map(|row| return row.value.clone());
    }

    #[test]
    fn the_save_of_a_running_game_is_not_written()
    {
        let root = fixture_root("editor-running-game");
        let live = root.join("live");
        std::fs::create_dir_all(&live).expect("create the live folder");
        let (mut ui, path) = editor_on_sample(&live);
        ui.inputs.game_root = root.display().to_string();
        assert_eq!(ui.game_root(), root);
        let sessions = crate::reporting::state_directory(&root).join("sessions");
        std::fs::create_dir_all(&sessions).expect("create the sessions folder");
        let session = serde_json::json!({
            "version": 1, "session_id": "running", "state": "materialized", "save_set": "main", "revision": "r",
            "profile": "p", "game_root": root.display().to_string(), "backend": "test",
            "roots": [{ "label": "saves", "path": live.display().to_string(), "pre_files": [], "pre_bytes": 0 }],
            "started_unix": 1, "updated_unix": 1, "cloud_sync": false, "external_changes": [], "live_owned": false,
            "notes": [],
        });
        std::fs::write(sessions.join("running.json"), session.to_string()).expect("write the running session");
        let before = std::fs::read(&path).expect("read the save");

        ui.save_editor_stage_address("player_info.money", "7");
        for output in [None, Some(live.join("GTASAsf3.b"))]
        {
            ui.save_editor_apply(output.as_ref());
            let error = ui.save_editor.error.clone().unwrap_or_default();
            assert!(error.contains("a session is running on") && error.contains("end it before editing its save"), "{error}");
        }
        assert_eq!(std::fs::read(&path).expect("read the save again"), before);
        assert_eq!(ui.save_editor.edits.len(), 1, "the edits stay");

        ui.save_editor_apply(Some(&root.join("copy.b")));
        assert!(root.join("copy.b").is_file(), "{:?}", ui.save_editor.error);
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
}
