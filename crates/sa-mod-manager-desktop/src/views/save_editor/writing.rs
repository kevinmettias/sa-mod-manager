//! Writing the staged edits, and what the editor shows after it.

use super::super::super::window::{ManagerWindow, SaveEditorLoaded, SavePlace};
use super::edit_save;
use super::save_bar::changes;
use crate::workspace::save_editing::edit::{LayoutPatchOptions, LayoutPatchRequest, edit_layout_save};
use crate::workspace::save_editing::running_session::refuse_running_save;
use crate::workspace::save_editing::taking_back::last_edit;
use crate::prelude::AppError;
use crate::workspace::SetSave;
use crate::workspace::save_write::OpenedSave;
use std::path::{Path, PathBuf};

/// Edits that are on disk now.
struct Written
{
    summary: String,
    /// What the user should know of it.
    notes: Vec<String>,
    place: SavePlace,
    /// In a new file, beside the save that is open.
    is_copy: bool,
}

impl ManagerWindow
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
            Ok(written) =>
            {
                if !written.is_copy
                {
                    self.save_editor_moved(&opened, &written.place);
                }
                self.save_editor_go_on(written, &source);
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }

    /// The panels that show the edited save go on with it as it is now.
    fn save_editor_moved(&mut self, opened: &SavePlace, place: &SavePlace)
    {
        if self.save_source.picked() == Some(opened)
        {
            self.save_source.pick(place.clone());
        }
    }

    /// Make the open save what it was before its last edit, which is the one the
    /// window names. Staged edits are not written by it and would no longer fit,
    /// so it waits until there are none.
    pub(super) fn save_editor_take_back(&mut self)
    {
        let Some(loaded) = self.save_editor.loaded.as_ref().filter(|_| return self.save_editor.edits.is_empty()) else
        {
            return;
        };
        let (opened, source) = (loaded.place.clone(), loaded.path.clone());
        let found = last_edit(&opened);
        // The marks on the checklist and the command line write to the save too.
        if found.as_ref().is_ok_and(|(_, edit)| return *edit != self.save_editor.last_edit)
        {
            let name = opened.describe();
            if self.save_editor_load(opened, source)
            {
                self.save_editor.error =
                    Some(format!("{name} changed since it was opened here, so nothing was taken back; this is what it is now"));
            }
            return;
        }
        let taken_back = found.and_then(|(bytes, edit)| {
            let edit = edit.ok_or_else(|| {
                return AppError::Usage(format!("{} was saved again since, so there is no edit to take back", opened.describe()));
            })?;
            return Ok((edit.take_back(&opened, &bytes, Some(&self.game_root()))?, edit));
        });
        match taken_back
        {
            Ok((taken_back, edit)) =>
            {
                self.save_editor_moved(&opened, &taken_back.place);
                let summary = format!("taken back: {}", edit.reason);
                self.save_editor_go_on(Written { summary, notes: Vec::new(), place: taken_back.place, is_copy: false }, &source);
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }

    /// Open the save that waits for the edits to be written, or else the one
    /// they were written to. When that cannot be read, the save that was open
    /// stays, and nothing is staged that is written already.
    fn save_editor_go_on(&mut self, written: Written, source: &Path)
    {
        let Written { summary, mut notes, place, is_copy } = written;
        let mut refusal = None;
        if let Some(waiting) = self.save_editor.waiting.take()
        {
            if self.save_editor_load(waiting.place, waiting.shown)
            {
                let opened = self.save_editor.message.take().unwrap_or_default();
                self.save_editor.message = Some(format!("{summary}; {opened}"));
                self.save_editor.tell_of_write(summary, notes);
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
        if !self.save_editor_load(place, shown)
        {
            let reason = self.save_editor.error.take().unwrap_or_default();
            notes.push(self.save_editor_stays_open(is_copy, &reason));
        }
        self.save_editor.error = refusal;
        self.save_editor.message = Some(summary.clone());
        self.save_editor.tell_of_write(summary, notes);
    }

    /// The edits are written, and the save they are in cannot be opened: go on with
    /// the one that is open, and return what to say of it. The edits are taken off
    /// it as one step, which Undo brings back.
    fn save_editor_stays_open(&mut self, is_copy: bool, reason: &str) -> String
    {
        let _ = self.save_editor.edits.discard_all();
        let Some(loaded) = &self.save_editor.loaded else
        {
            return format!("the save cannot be opened here: {reason}");
        };
        let open = loaded.place.describe();
        self.save_editor.path_input = match &loaded.place
        {
            SavePlace::File(path) => path.display().to_string(),
            SavePlace::InSet(_) => String::new(),
        };
        return if is_copy
        {
            format!("the copy has the edits, and it cannot be opened here: {reason}. {open} is still open, without them")
        }
        else
        {
            format!("the save has the edits, and it cannot be read again: {reason}. What is shown is {open} before them")
        };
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
            summary: summary(loaded.count(report.changes.iter().map(|change| return change.address.as_str())), &report.output, report.backup.as_deref(), report.checksum_ok),
            notes: report.notes,
            place: written_place(report.in_set, &report.output),
            is_copy: output.is_some(),
        });
    }
    let Some(save) = &loaded.save else
    {
        return Err(AppError::Usage("no save is loaded".to_string()));
    };
    let opened = OpenedSave { in_set, ..save.opened(source) };
    let mut report = edit_save(&save.codec, opened, output.map(PathBuf::as_path), None, edits)?;
    // What the reader said of the save before the edit is no news of the edit.
    report.notes.retain(|note| return !save.notes.contains(note));
    return Ok(Written {
        summary: summary(loaded.count(report.changes.iter().map(|change| return change.address.as_str())), &report.output, report.backup.as_deref(), report.checksum_ok),
        notes: report.notes,
        place: written_place(report.in_set, &report.output),
        is_copy: output.is_some(),
    });
}

fn summary(count: usize, output: &str, backup: Option<&str>, checksum_ok: bool) -> String
{
    return format!(
        "wrote {} to {output}; backup {}; checksum {}",
        changes(count),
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

    fn place(ui: &ManagerWindow) -> Option<SavePlace>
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
        assert_eq!(ui.save_editor.edits.len(), 2);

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
        assert!(ui.save_editor.message.clone().unwrap_or_default().contains("wrote 1 change to"));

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

    #[test]
    fn a_written_edit_is_taken_back_with_the_editor_open()
    {
        let root = fixture_root("editor-take-back");
        let (mut ui, save) = editor_on_sample(&root);
        let before = std::fs::read(&save).expect("read the save");
        assert!(ui.save_editor.last_edit.is_none(), "the game wrote it");
        ui.save_editor_stage_address("player_info.money", "7");
        ui.save_editor_handle_action(Some(SaveEditorAction::Apply));
        assert_eq!(ui.save_editor.last_edit.as_ref().map(|edit| return edit.what()), Some("Money"));

        ui.save_editor_stage_address("player_info.money", "8");
        ui.save_editor_handle_action(Some(SaveEditorAction::TakeBack));
        assert_eq!(ui.save_editor.edits.len(), 2, "a staged edit is not lost by it");
        ui.save_editor_handle_action(Some(SaveEditorAction::Undo));
        ui.save_editor_handle_action(Some(SaveEditorAction::TakeBack));
        assert!(ui.save_editor.message.clone().unwrap_or_default().contains("taken back"), "{:?}", ui.save_editor.error);
        assert_eq!(std::fs::read(&save).expect("read the save"), before);
        assert!(ui.save_editor.last_edit.is_none());
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn only_the_edit_the_window_names_is_taken_back()
    {
        let root = fixture_root("editor-take-back-other");
        let (mut ui, save) = editor_on_sample(&root);
        ui.save_editor_stage_address("player_info.money", "7");
        ui.save_editor_handle_action(Some(SaveEditorAction::Apply));
        // The checklist or the command line writes to the save meanwhile.
        let bytes = std::fs::read(&save).expect("read the save");
        let (_, own) = last_edit(&SavePlace::File(save.clone())).expect("read the edit");
        own.expect("the edit").take_back(&SavePlace::File(save.clone()), &bytes, None).expect("written elsewhere");
        let now = std::fs::read(&save).expect("read the save");
        ui.save_editor_handle_action(Some(SaveEditorAction::TakeBack));
        assert_eq!(std::fs::read(&save).expect("read the save"), now, "nothing was written");
        let told = ui.save_editor.error.clone().unwrap_or_default();
        assert!(told.contains("changed since it was opened here"), "{told}");
        assert!(ui.save_editor.last_edit.is_none(), "it shows the save as it is now");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn notes(ui: &ManagerWindow) -> Vec<String>
    {
        return ui.save_editor.write_report.as_ref().map(|report| return report.notes.clone()).unwrap_or_default();
    }

    /// Every text that one frame of the editor's window shows.
    fn shown_texts(ui: &mut ManagerWindow) -> String
    {
        use eframe::egui::{Context, Pos2, RawInput, Rect, Shape, vec2};
        fn collect(shape: &Shape, texts: &mut String)
        {
            match shape
            {
                Shape::Text(text) => texts.push_str(text.galley.text()),
                Shape::Vec(shapes) => shapes.iter().for_each(|shape| return collect(shape, texts)),
                _ => {}
            }
        }
        let context = Context::default();
        let mut texts = String::new();
        // The first frame only measures.
        for _ in 0..2
        {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1000.0))), ..RawInput::default() };
            let output = context.run(input, |context| return ui.save_editor_window(context));
            texts.clear();
            output.shapes.iter().for_each(|shape| return collect(&shape.shape, &mut texts));
        }
        return texts;
    }

    #[test]
    fn the_notes_of_a_write_stay_until_the_next_one()
    {
        let root = fixture_root("editor-write-notes");
        let (mut ui, _) = editor_on_sample(&root);
        // This small save has none of the numbers that belong to it.
        ui.save_editor_stage_address("stats.int.133", "100");
        ui.save_editor_handle_action(Some(SaveEditorAction::Apply));
        let told = notes(&ui);
        assert!(told.iter().any(|note| return note.contains("Michelle: only the field itself was changed")), "{told:?}");
        assert_eq!(told.len(), 1, "what was known of the save before is not told again: {told:?}");
        assert!(shown_texts(&mut ui).contains("only the field itself was changed"));

        ui.save_editor_stage_address("player_info.money", "7");
        assert!(shown_texts(&mut ui).contains("only the field itself was changed"), "still there while more is edited");
        ui.save_editor_handle_action(Some(SaveEditorAction::Apply));
        assert_eq!(notes(&ui), Vec::<String>::new());
        assert!(!shown_texts(&mut ui).contains("only the field itself was changed"));
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_copy_that_cannot_be_opened_leaves_the_save_open_without_its_edits()
    {
        let root = fixture_root("editor-unread-copy");
        let (mut ui, save) = editor_on_sample(&root);
        ui.save_editor_stage_address("player_info.money", "7");
        // The package tells its saves by the end of their name.
        let copy = root.join("backup.sav");
        ui.save_editor_handle_action(Some(SaveEditorAction::SaveAs(copy.clone())));
        assert!(copy.is_file());
        assert_eq!(place(&ui), Some(SavePlace::File(save.clone())));
        assert!(ui.save_editor.edits.is_empty(), "they are in the copy already");
        assert_eq!(ui.save_editor.error, None, "one message says it all");
        assert!(ui.save_editor.message.clone().unwrap_or_default().contains("wrote 1 change to"));
        let told = notes(&ui).join("\n");
        assert!(told.contains("the copy has the edits, and it cannot be opened here") && told.contains("is still open"), "{told}");
        assert_eq!(ui.save_editor.path_input, save.display().to_string());
        ui.save_editor_handle_action(Some(SaveEditorAction::Undo));
        assert_eq!(ui.save_editor.edits.get("player_info.money"), Some("7"), "and can be staged again");

        // One that can be opened is the save to go on with.
        let copy = root.join("GTASAsf3.b");
        ui.save_editor_handle_action(Some(SaveEditorAction::SaveAs(copy.clone())));
        assert_eq!(place(&ui), Some(SavePlace::File(copy)));
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn money(ui: &ManagerWindow) -> Option<String>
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
        assert_eq!(ui.save_editor.edits.len(), 2, "the edits stay");

        ui.save_editor_apply(Some(&root.join("copy.b")));
        assert!(root.join("copy.b").is_file(), "{:?}", ui.save_editor.error);
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
}
