//! The Saves tab: the save the other panels follow, the discovered saves,
//! snapshots, the backup policy and what is known about older saves.

use eframe::egui;
use crate::views::switch::switch_line;
use super::cards::{CARD_GAP, fold};
use super::chips::{badge, choice};
use super::icons::{Icon, Weight, icon_button, labeled_button};
use super::moments::{ago, when as moment};
use super::save_picker::{campaign_color, readable_name};
use super::page_columns::{PageColumn, page_columns};
use super::page_parts::{ListLine, LongList, card_group, list_lines, fact_line, fold_card, page_head, titled_card, told, text_field};
use super::super::state::UiTab;
use super::super::window::{
    ROW_HEIGHT, ManagerWindow, SavePlace, SaveTitle, SaveTitles,
};
use crate::theme::{self, colors};
use crate::prelude::{local_day, unix_now};
use crate::workspace::{SaveFile, SaveSnapshotSummary, SetRevisionSaves};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use super::{COMPACT_FIELD_WIDTH, LAUNCH_ARGS_FIELD_WIDTH, local_datetime, human_bytes};

/// How many lines a list shows before somebody asks for all of them.
const FIRST_SAVES: usize = 8;
const FIRST_DAYS: usize = 5;
const FIRST_RECORDS: usize = 10;

const DAY_SECONDS: u64 = 24 * 60 * 60;

/// What the user clicked beside a save, applied after the list is drawn.
enum SaveAction
{
    Edit { place: SavePlace, shown: PathBuf },
    Show { place: SavePlace, tab: UiTab },
    /// Have the save set go on from this revision again.
    GoBack { set: String, revision: String },
}

/// One save of a list, wherever it lies.
struct SaveLine<'a>
{
    place: SavePlace,
    shown: &'a Path,
    /// The name of its file.
    name: &'a str,
    /// What the game calls it, once that was read.
    title: Option<&'a SaveTitle>,
    told: String,
    hint: String,
    /// The Completion and Map tabs show this one.
    is_followed: bool,
    /// An old revision has no Edit: a session goes on from the active one.
    can_edit: bool,
    /// The set and the revision to go back to.
    earlier: Option<[&'a str; 2]>,
}

impl SaveLine<'_>
{
    fn show(self, ui: &mut egui::Ui) -> Option<SaveAction>
    {
        let mut action = None;
        let colors = colors(ui);
        let [title, told] = save_words(self.name, self.title, &self.told);
        // The saves of a game and its episodes lie together, and are told apart by this.
        let campaign = self.title.and_then(|title| return title.campaign.as_ref());
        let told = campaign.map_or(told.clone(), |campaign| return format!("{}  ·  {told}", campaign.name));
        let of_campaign = campaign.map(|campaign| return theme::ink(ui, campaign_color(campaign)));
        let line = ListLine {
            icon: Icon::Saves,
            color: if self.title.is_some_and(|title| return title.unread.is_some()) { colors.danger } else if self.is_followed { colors.accent } else { of_campaign.unwrap_or(colors.muted) },
            title: &title,
            told: &told,
            is_chosen: self.is_followed,
        };
        let response = line.show(ui, |ui| {
            for (icon, text, hint, tab) in [
                (Icon::Map, "Map", "Show this save on the map", UiTab::Map),
                (Icon::Completion, "Checklist", "What this save has left to do", UiTab::Completion),
            ]
            {
                if labeled_button(ui, icon, text, Weight::Plain).on_hover_text(hint).clicked()
                {
                    action = Some(SaveAction::Show { place: self.place.clone(), tab });
                }
            }
            if self.can_edit && labeled_button(ui, Icon::Edit, "Edit", Weight::Plain).on_hover_text("Open it in the save editor").clicked()
            {
                action = Some(SaveAction::Edit { place: self.place.clone(), shown: self.shown.to_path_buf() });
            }
            if let Some([set, revision]) = self.earlier
                && labeled_button(ui, Icon::Clock, "Go back to it", Weight::Plain)
                    .on_hover_text("The next launch goes on from this revision. The newer ones stay in the list")
                    .clicked()
            {
                action = Some(SaveAction::GoBack { set: set.to_string(), revision: revision.to_string() });
            }
            if self.is_followed
            {
                badge(ui, "Shown now", colors.accent).on_hover_text("Completion and Map show this save");
            }
        });
        let unread = self.title.and_then(|title| return title.unread.as_ref());
        response.on_hover_text(unread.map_or(self.hint.clone(), |reason| return format!("{}\n{reason}", self.hint)));
        return action;
    }
}

/// The title of a save's line and what stands under it: what the game calls the
/// save and how far it is, and else the name of its file.
fn save_words(file_name: &str, title: Option<&SaveTitle>, told: &str) -> [String; 2]
{
    let unknown = SaveTitle::default();
    let title = title.unwrap_or(&unknown);
    if title.unread.is_some()
    {
        return [file_name.to_string(), format!("Cannot be read  ·  {told}")];
    }
    let percent = title.percent.as_ref().map(|percent| return format!("{percent} done"));
    let told = [title.played.as_deref(), Some(told)].into_iter().flatten().collect::<Vec<_>>().join("  ·  ");
    // A name of thirty digits says nothing in a title, and stands in the hint.
    let is_readable = readable_name(file_name).is_some();
    let (heading, rest) = match (&title.name, percent)
    {
        (Some(name), percent) => (name.clone(), [percent, Some(told), is_readable.then(|| return file_name.to_string())]),
        (None, Some(percent)) if !is_readable => (percent, [Some(told), None, None]),
        (None, percent) => (file_name.to_string(), [percent, Some(told), None]),
    };
    let rest: Vec<String> = rest.into_iter().flatten().collect();
    return [heading, rest.join("  ·  ")];
}

/// The snapshots by the day they were taken, the newest first as they come.
fn days_of(snapshots: &[SaveSnapshotSummary], now: u64) -> Vec<(String, Vec<&SaveSnapshotSummary>)>
{
    let (today, yesterday) = (local_day(now), local_day(now.saturating_sub(DAY_SECONDS)));
    let mut days: Vec<(String, Vec<&SaveSnapshotSummary>)> = Vec::new();
    for snapshot in snapshots
    {
        let day = local_day(snapshot.created_unix);
        let name = match day
        {
            Some(_) if day == today => "Today".to_string(),
            Some(_) if day == yesterday => "Yesterday".to_string(),
            Some(_) => local_datetime(snapshot.created_unix).split(", ").next().unwrap_or_default().to_string(),
            None => "At an unknown time".to_string(),
        };
        match days.last_mut().filter(|(last, _)| return *last == name)
        {
            Some((_, of_day)) => of_day.push(snapshot),
            None => days.push((name, vec![snapshot])),
        }
    }
    return days;
}

/// The time of `24 Dec 2026, 00:38`.
fn time_of(moment: &str) -> &str
{
    return moment.rsplit(", ").next().unwrap_or(moment);
}

/// Whether the files are the saves of this revision, each written at the same
/// time and none beside them.
fn are_the_saves_of(revision: &SetRevisionSaves, files: &[SaveFile]) -> bool
{
    let of_set = revision.saves.iter().map(|save| return (save.save.file_name(), save.bytes, save.written_unix));
    let of_folder = files.iter().map(|file| {
        let name = Path::new(&file.path).file_name().and_then(|name| return name.to_str());
        return (name.unwrap_or(&file.name), file.size, file.mtime_unix);
    });
    return !files.is_empty() && of_set.collect::<BTreeSet<_>>() == of_folder.collect::<BTreeSet<_>>();
}

/// The saves of one revision of a save set.
fn revision_lines(ui: &mut egui::Ui, revision: &SetRevisionSaves, followed: Option<&SavePlace>, titles: &SaveTitles) -> Option<SaveAction>
{
    let mut action = None;
    for save in &revision.saves
    {
        let when = if save.written_unix == 0 { revision.captured_unix } else { save.written_unix };
        // All saves of the active revision came with it, for one reason.
        let reason = (!revision.is_active).then(|| return revision.reason.clone());
        let place = SavePlace::InSet(save.save.clone());
        let path = place.path();
        let line = SaveLine {
            name: save.save.file_name(),
            title: titles.of(&place, when),
            told: [Some(moment(when)), Some(human_bytes(save.bytes)), reason].into_iter().flatten().collect::<Vec<_>>().join("  ·  "),
            hint: format!(
                "Saved {}\n{}\nRevision {}, stored {}: {}",
                local_datetime(when),
                save.save.file_name(),
                revision.id,
                local_datetime(revision.captured_unix),
                revision.reason
            ),
            is_followed: followed == Some(&place),
            can_edit: revision.is_active,
            earlier: (!revision.is_active).then_some([save.save.set.as_str(), revision.id.as_str()]),
            shown: &path,
            place,
        };
        action = line.show(ui).or(action.take());
    }
    return action;
}

impl ManagerWindow
{
    /// The Saves tab: the followed save, discovered slots, snapshots and policy.
    pub(crate) fn saves_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        self.saves_head(ui);
        if self.package_notice(ui)
        {
            return;
        }
        page_columns(ui, self, [
            PageColumn::new(1.0, |window, ui| {
                window.set_saves_list(ui);
                window.save_slots(ui);
            }),
            PageColumn::new(1.0, |window, ui| {
                window.save_snapshots(ui);
                window.more_about_saves(ui);
            }),
        ]);
        self.save_titles.read_wanted(ui.ctx(), &self.game_root());
    }

    fn more_about_saves(&mut self, ui: &mut egui::Ui)
    {
        card_group(ui, "More about saves", |ui| {
            fold_card(Icon::Sliders, "Backups and save folder", "What is copied before a launch, how many copies stay, and where").show(ui, |ui| self.save_policy(ui));
            fold_card(Icon::Search, "Which mods was a save made with?", "Compares the date of a save with the mods that were there").show(ui, |ui| self.save_reconstruction(ui));
            let count = format!("{} kept", self.save_panel.provenance.len());
            fold_card(Icon::Clock, "History of saves", &count).show(ui, |ui| self.save_provenance(ui));
        });
    }

    fn saves_head(&mut self, ui: &mut egui::Ui)
    {
        let root = self.save_panel.policy.as_ref().and_then(|policy| return policy.save_root.as_ref());
        let folder = root.map_or_else(|| return "The saves of this game and their copies".to_string(), |root| return root.display().to_string());
        page_head(ui, "Saves", &folder, |ui| {
            if icon_button(ui, Icon::Reload, "Look at the save folder again").clicked()
            {
                self.refresh_saves();
            }
            if labeled_button(ui, Icon::Edit, "Save editor", Weight::Plain).on_hover_text("Inspect and edit every field of a compatible save").clicked()
            {
                self.reopen_save_editor();
            }
            if labeled_button(ui, Icon::Flag, "Record", Weight::Plain)
                .on_hover_text("Record current saves under the selected profile (for manual launches)")
                .clicked()
            {
                self.record_saves_now();
            }
            if labeled_button(ui, Icon::Copy, "Snapshot now", Weight::Main).on_hover_text("Copy the current saves to the backup folder").clicked()
            {
                self.snapshot_saves_now();
            }
        });
        if let Some(Err(message)) = &self.save_panel.newest
        {
            ui.add(egui::Label::new(egui::RichText::new(message).color(colors(ui).warning)).wrap());
        }
    }

    /// The save the Completion and Map tabs show.
    fn followed_save(&self) -> Option<SavePlace>
    {
        let newest = || return self.save_panel.newest.as_ref()?.as_ref().ok().map(|save| return &save.place);
        return self.save_source.picked().or_else(newest).cloned();
    }

    /// The saves of the profile's save set: the ones its next session begins
    /// from, and the ones before them.
    fn set_saves_list(&mut self, ui: &mut egui::Ui)
    {
        let followed = self.followed_save();
        let followed = followed.as_ref();
        let action = match &self.save_panel.set
        {
            None | Some(Ok(None)) => return,
            Some(Err(reason)) =>
            {
                let warning = colors(ui).warning;
                titled_card(ui, Icon::Person, "Saves of this profile", |ui| {
                    ui.colored_label(warning, format!("The save set could not be read: {reason}"));
                });
                None
            }
            Some(Ok(Some(history))) =>
            {
                let mut action = None;
                titled_card(ui, Icon::Person, "Saves of this profile", |ui| {
                    told(ui, &format!("The next launch of this profile puts these in the game's folder. Save set: {}", history.set));
                    match history.active()
                    {
                        Some(active) => action = revision_lines(ui, active, followed, &self.save_titles),
                        None => told(ui, "Nothing was saved in it yet."),
                    }
                });
                let earlier = history.others().count();
                if earlier > 0
                {
                    let title = "Saves of this profile from before";
                    let count = format!("{earlier} kept; any of them can be gone back to");
                    fold_card(Icon::Clock, title, &count).show(ui, |ui| {
                        let list = LongList::new(ui, "set_history", [earlier, FIRST_SAVES]);
                        for revision in history.others().take(list.shown(ui))
                        {
                            action = revision_lines(ui, revision, followed, &self.save_titles).or(action.take());
                        }
                        list.more_button(ui);
                    });
                }
                action
            }
        };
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
                self.choose_save(Some(place));
                self.tab = tab;
            }
        }
    }

    /// The saves that the game finds now. Where they are the ones listed above,
    /// one line says so and opens them.
    fn save_slots(&mut self, ui: &mut egui::Ui)
    {
        const TITLE: &str = "Saves in the game's folder";
        let above = match &self.save_panel.set
        {
            Some(Ok(Some(history))) => history.active(),
            _ => None,
        };
        let mut action = None;
        if above.is_some_and(|above| return are_the_saves_of(above, &self.save_panel.files))
        {
            let count = self.save_panel.files.len();
            let about = if count == 1 { "The save above".to_string() } else { format!("The same {count} saves as above") };
            fold_card(Icon::Saves, TITLE, &about).show(ui, |ui| action = self.save_slot_lines(ui));
        }
        else
        {
            titled_card(ui, Icon::Saves, TITLE, |ui| action = self.save_slot_lines(ui));
        }
        self.apply_save_action(action);
    }

    fn save_slot_lines(&self, ui: &mut egui::Ui) -> Option<SaveAction>
    {
        let followed = self.followed_save();
        let mut action = None;
        if let Some(reason) = &self.save_panel.files_error
        {
            ui.colored_label(colors(ui).warning, format!("The saves could not be listed: {reason}"));
            return None;
        }
        if self.save_panel.files.is_empty()
        {
            told(ui, "No save of this game was found there.");
            return None;
        }
        let list = LongList::new(ui, "save_slots", [self.save_panel.files.len(), FIRST_SAVES]);
        list_lines(ui, |ui| {
            for save in self.save_panel.files.iter().take(list.shown(ui))
            {
                let path = PathBuf::from(&save.path);
                let place = SavePlace::File(path.clone());
                let line = SaveLine {
                    name: &save.name,
                    title: self.save_titles.of(&place, save.mtime_unix),
                    told: format!("{}  ·  {}", moment(save.mtime_unix), human_bytes(save.size)),
                    hint: format!("Saved {}\n{}", local_datetime(save.mtime_unix), save.path),
                    is_followed: followed.as_ref() == Some(&place),
                    can_edit: true,
                    earlier: None,
                    shown: &path,
                    place,
                };
                action = line.show(ui).or(action.take());
            }
        });
        list.more_button(ui);
        return action;
    }

    fn save_snapshots(&mut self, ui: &mut egui::Ui)
    {
        let mut restored = None;
        titled_card(ui, Icon::Copy, "Snapshots", |ui| {
            if self.save_panel.snapshots.is_empty()
            {
                told(ui, "No copy of the saves was made yet. Snapshot now makes one, and so does each launch unless that is switched off below.");
                return;
            }
            switch_line(ui, &mut self.save_panel.force_restore, "Allow overwriting newer saves")
                .on_hover_text("Without this, restoring a snapshot refuses when the live save is newer");
            let days = days_of(&self.save_panel.snapshots, unix_now());
            let list = LongList::new(ui, "save_snapshots", [days.len(), FIRST_DAYS]);
            for (index, (day, snapshots)) in days.iter().take(list.shown(ui)).enumerate()
            {
                let count = if snapshots.len() == 1 { "1 snapshot".to_string() } else { format!("{} snapshots", snapshots.len()) };
                let title = theme::strong(ui, format!("{day}  ·  {count}"), theme::BODY_SIZE);
                fold(title).id_salt(("snapshots_of", day)).default_open(index == 0).show_unindented(ui, |ui| {
                    restored = self.snapshot_lines(ui, snapshots).or(restored.take());
                });
            }
            list.more_button(ui);
        });
        if let Some(snapshot) = restored
        {
            self.request_restore_save_snapshot(&snapshot);
        }
    }

    /// The snapshots of one day, and the one to go back to.
    fn snapshot_lines(&self, ui: &mut egui::Ui, snapshots: &[&SaveSnapshotSummary]) -> Option<String>
    {
        let mut restored = None;
        let color = colors(ui).muted;
        let newest_of = |snapshot: &SaveSnapshotSummary| return self.save_panel.snapshot_saves.get(&snapshot.id);
        list_lines(ui, |ui| {
            for (index, snapshot) in snapshots.iter().enumerate()
            {
                let newest = newest_of(snapshot);
                let state = |save: &SaveFile| return (save.name.clone(), save.mtime_unix);
                let before = snapshots.get(index.saturating_add(1)).and_then(|before| return newest_of(before));
                let is_the_same = newest.is_some() && newest.map(state) == before.map(state);
                let title = newest.and_then(|save| {
                    return self.save_titles.of(&SavePlace::File(PathBuf::from(&save.path)), save.mtime_unix)?.line();
                });
                let files = if snapshot.files == 1 { "1 file".to_string() } else { format!("{} files", snapshot.files) };
                let same = is_the_same.then(|| return "nothing saved since the one before".to_string());
                let parts = [title, same, Some(files), Some(human_bytes(snapshot.bytes))];
                let about = parts.into_iter().flatten().collect::<Vec<_>>().join("  ·  ");
                let taken = local_datetime(snapshot.created_unix);
                let line = ListLine { icon: Icon::Copy, color, title: time_of(&taken), told: &about, is_chosen: false };
                let response = line.show(ui, |ui| {
                    if labeled_button(ui, Icon::Clock, "Restore", Weight::Plain).on_hover_text("Put these saves back in the game's folder").clicked()
                    {
                        restored = Some(snapshot.id.clone());
                    }
                });
                let saved = newest.map(|save| return format!("\nIts newest save is {}, from {}", save.name, local_datetime(save.mtime_unix)));
                response.on_hover_text(format!("Taken {taken}{}\n{}", saved.unwrap_or_default(), snapshot.id));
            }
        });
        return restored;
    }

    fn save_policy(&mut self, ui: &mut egui::Ui)
    {
        egui::Grid::new("save_policy_grid").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
            ui.label("Before each launch");
            ui.horizontal(|ui| {
                for (mode, text) in [("snapshot", "Copy the saves"), ("prompt", "Ask"), ("off", "Do nothing")]
                {
                    choice(ui, &mut self.inputs.save.mode, mode.to_string(), text, None);
                }
            });
            ui.end_row();
            ui.label("Snapshots to keep");
            ui.add_sized(
                [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                text_field(&mut self.inputs.save.retention_input),
            )
            .on_hover_text("The newest ones. The last one of each of the 30 days before stays too, for \"Progress over the saves\"");
            ui.end_row();
            ui.label("Save folder");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                text_field(&mut self.inputs.save.root_input),
            );
            ui.end_row();
            ui.label("Backup folder");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                text_field(&mut self.inputs.save.backup_dir_input),
            );
            ui.end_row();
        });
        ui.horizontal(|ui| {
            if labeled_button(ui, Icon::Check, "Save for this profile", Weight::Main).on_hover_text("Store these four for the selected profile").clicked()
            {
                self.save_profile_save_policy_from_ui();
            }
            if ui.button("Use the general settings").on_hover_text("Forget what this profile says, and follow the settings again").clicked()
            {
                self.clear_profile_save_policy();
            }
        });
    }

    fn save_reconstruction(&mut self, ui: &mut egui::Ui)
    {
        told(ui, "Finds the mod archives that were near a save's date. This is a guess, not a record.");
        let mut reconstruct = false;
        ui.horizontal(|ui| {
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                text_field(&mut self.inputs.save.query)
                    .hint_text("save path or file name (blank = newest)"),
            );
            reconstruct = ui.button("Find out").clicked();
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
        let records = &self.save_panel.provenance;
        if records.is_empty()
        {
            told(ui, "No save was recorded yet.");
            return;
        }
        let list = LongList::new(ui, "save_records", [records.len(), FIRST_RECORDS]);
        for record in records.iter().rev().take(list.shown(ui))
        {
            let (when, what) = provenance_line(record);
            ui.scope(|ui| fact_line(ui, &when.map(ago).unwrap_or_default(), &what))
                .response
                .on_hover_text(format!("{}\n{record}", when.map(local_datetime).unwrap_or_default()));
        }
        list.more_button(ui);
    }
}

/// When something happened to a save, and what, in words.
fn provenance_line(record: &serde_json::Value) -> (Option<u64>, String)
{
    let text = |key: &str| return record.get(key).and_then(serde_json::Value::as_str).unwrap_or_default();
    let when = ["created_unix", "restored_unix", "recorded_unix", "mtime_unix"]
        .iter()
        .find_map(|key| return record.get(key).and_then(serde_json::Value::as_u64));
    let what = match text("kind")
    {
        "snapshot" => "Snapshot taken",
        "observed" => "Save changed during a run",
        "recorded" => "Save recorded",
        "restore-started" => "Restore started",
        "restored" => "Snapshot restored",
        _ => return (when, record.to_string()),
    };
    let mut line = what.to_string();
    let name = if text("save").is_empty() { text("snapshot") } else { text("save") };
    if !name.is_empty()
    {
        line.push_str(&format!(": {name}"));
    }
    if !text("profile").is_empty()
    {
        line.push_str(&format!(", profile {}", text("profile")));
    }
    return (when, line);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::workspace::{ListedSetSave, SetSave};

    #[test]
    fn the_save_history_reads_as_sentences()
    {
        let (when, line) = provenance_line(&serde_json::json!({
            "version": 1, "kind": "snapshot", "created_unix": 86_400, "snapshot": "save-a-1", "profile": "a",
        }));
        assert_eq!(when, Some(86_400));
        assert_eq!(line, "Snapshot taken: save-a-1, profile a");
        let (when, line) = provenance_line(&serde_json::json!({ "kind": "observed", "save": "slot1" }));
        assert_eq!((when, line.as_str()), (None, "Save changed during a run: slot1"));
        let unknown = serde_json::json!({ "kind": "later", "save": "slot1" });
        assert_eq!(provenance_line(&unknown).1, unknown.to_string(), "an unknown record is shown whole");
    }

    #[test]
    fn snapshots_stand_under_the_day_they_were_taken()
    {
        let now = unix_now();
        let taken = |id: &str, created_unix: u64| {
            return SaveSnapshotSummary {
                id: id.to_string(),
                created_unix,
                profile: String::new(),
                files: 1,
                bytes: 1,
                directory: String::new(),
            };
        };
        let old = now.saturating_sub(DAY_SECONDS * 40);
        let snapshots = [taken("b", now), taken("a", now), taken("y", now.saturating_sub(DAY_SECONDS)), taken("o", old)];
        let days = days_of(&snapshots, now);
        let told: Vec<(&str, usize)> = days.iter().map(|(day, of_day)| return (day.as_str(), of_day.len())).collect();
        let named = local_datetime(old);
        assert_eq!(told, [("Today", 2), ("Yesterday", 1), (named.split(", ").next().unwrap_or_default(), 1)]);
        assert_eq!(time_of("24 Dec 2026, 00:38"), "00:38");
    }

    #[test]
    fn the_folder_is_told_to_hold_the_saves_of_the_set_only_while_it_does()
    {
        let file = |name: &str, mtime_unix: u64| {
            return SaveFile { path: format!("saves/{name}"), name: name.to_string(), size: 7, mtime_unix, slot: None };
        };
        let in_set = |name: &str, written_unix: u64| {
            let save = SetSave {
                game_root: PathBuf::new(),
                set: "main".to_string(),
                revision: "r".to_string(),
                folder: "saves".to_string(),
                file: format!("deeper/{name}"),
            };
            return ListedSetSave { save, bytes: 7, written_unix, content: PathBuf::new() };
        };
        let revision = SetRevisionSaves {
            id: "r".to_string(),
            captured_unix: 9,
            reason: String::new(),
            is_active: true,
            saves: vec![in_set("one", 1), in_set("two", 2)],
        };
        assert!(are_the_saves_of(&revision, &[file("two", 2), file("one", 1)]), "in whatever order");
        assert!(!are_the_saves_of(&revision, &[file("one", 1), file("two", 3)]), "the game wrote one since");
        assert!(!are_the_saves_of(&revision, &[file("one", 1)]) && !are_the_saves_of(&revision, &[]));
    }

    #[test]
    fn a_save_goes_by_what_the_game_calls_it()
    {
        let title = |name: Option<&str>, percent: Option<&str>| {
            return SaveTitle { name: name.map(str::to_string), percent: percent.map(str::to_string), ..SaveTitle::default() };
        };
        let played = SaveTitle { played: Some("2 h played".to_string()), ..title(None, Some("50%")) };
        let digits = format!("_{}.bbsave", "0123456789".repeat(3));
        for (file, title, expected) in [
            ("SGTA50000", None, ["SGTA50000", "now"]),
            ("SGTA50000", Some(title(Some("A Job"), Some("50.8%"))), ["A Job", "50.8% done  ·  now  ·  SGTA50000"]),
            ("GTASAsf1.b", Some(title(None, Some("3%"))), ["GTASAsf1.b", "3% done  ·  now"]),
            (digits.as_str(), Some(title(None, Some("50%"))), ["50% done", "now"]),
            (digits.as_str(), Some(played), ["50% done", "2 h played  ·  now"]),
            (digits.as_str(), Some(title(None, None)), [digits.as_str(), "now"]),
            ("SGTA50000", Some(SaveTitle { unread: Some("cut off".to_string()), ..title(None, None) }), ["SGTA50000", "Cannot be read  ·  now"]),
        ]
        {
            assert_eq!(save_words(file, title.as_ref(), "now"), expected, "{file}");
        }
    }
}
