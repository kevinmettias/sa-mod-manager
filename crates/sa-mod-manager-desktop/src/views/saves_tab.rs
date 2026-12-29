//! The Saves tab: the save the other panels follow, the discovered saves,
//! snapshots, the backup policy and what is known about older saves.

use std::cell::RefCell;
use eframe::egui;
use crate::views::switch::switch_line;
use super::cards::{CARD_GAP, fold};
use super::chips::choice;
use super::hint::Explained;
use super::hints;
use super::icons::{Icon, Weight, icon_button, labeled_button};
use super::moments::{ago, has_twin};
use super::map_view::saved_spot::SpotPictures;
use self::save_card::{KnownOfSaves, SaveAction, SaveLine};
use super::page_columns::{PageColumn, page_columns};
use super::page_parts::{ListLine, LongList, card_group, counted, left_label, list_lines, fact_line, fold_card, page_head, titled_card, told, text_field};
use super::super::window::{
    ROW_HEIGHT, ManagerWindow, SavePlace,
};
use crate::theme::{self, colors};
use crate::prelude::{local_day, unix_now};
use crate::workspace::{SaveFile, SaveSnapshotSummary, SetRevisionSaves};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use super::{LAUNCH_ARGS_FIELD_WIDTH, local_datetime, human_bytes};

mod save_card;

/// How many lines a list shows before somebody asks for all of them.
const FIRST_SAVES: usize = 8;
/// Why the state after a session is kept, as the records say it.
const AFTER_A_GAME: &str = "managed session end";
/// So many earlier states in a column of their own.
const FIRST_BESIDE: usize = 5;
const FIRST_DAYS: usize = 5;
const FIRST_RECORDS: usize = 10;

const DAY_SECONDS: u64 = 24 * 60 * 60;
/// The names of the backup settings stand in a column.
const POLICY_LABEL: f32 = 124.0;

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
fn revision_lines(ui: &mut egui::Ui, revision: &SetRevisionSaves, known: KnownOfSaves<'_>, pictures: &mut Option<SpotPictures<'_>>) -> Option<SaveAction>
{
    let mut action = None;
    let written: Vec<u64> = revision.saves.iter().map(|save| return save.written_unix).collect();
    for save in &revision.saves
    {
        let when = if save.written_unix == 0 { revision.captured_unix } else { save.written_unix };
        // All saves of the active revision came with it, for one reason.
        // That it was kept after a game is as usual, and not worth a word.
        let reason = (!revision.is_active && revision.reason != AFTER_A_GAME).then(|| return revision.reason.clone());
        let place = SavePlace::InSet(save.save.clone());
        let path = place.path();
        let line = SaveLine {
            name: save.save.file_name(),
            written_unix: when,
            has_twin: has_twin(when, &written),
            told: [Some(ago(when)), reason].into_iter().flatten().collect::<Vec<_>>().join("  ·  "),
            hint: format!(
                "Saved {}\n{}, {}\nRevision {}, stored {}: {}",
                local_datetime(when),
                save.save.file_name(),
                human_bytes(save.bytes),
                revision.id,
                local_datetime(revision.captured_unix),
                revision.reason
            ),
            can_edit: revision.is_active,
            earlier: (!revision.is_active).then_some([save.save.set.as_str(), revision.id.as_str()]),
            shown: &path,
            place,
        };
        action = line.show(ui, known, pictures.as_mut()).or(action.take());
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
        self.follow_map(ui.ctx());
        let page = ui.available_width();
        self.with_spot_pictures(ui, |window, ui, pictures| {
            let pictures = RefCell::new(pictures);
            let is_beside = |ui: &egui::Ui| return ui.available_width() < page - CARD_GAP;
            page_columns(ui, window, [
                PageColumn::new(1.0, |window, ui| {
                    window.set_saves_list(ui, &mut pictures.borrow_mut());
                    if !is_beside(ui)
                    {
                        window.earlier_saves(ui, &mut pictures.borrow_mut(), false);
                    }
                    window.save_slots(ui, &mut pictures.borrow_mut());
                    window.more_about_saves(ui);
                }),
                // What there is to go back to, all of it in one place.
                PageColumn::new(1.0, |window, ui| {
                    if is_beside(ui)
                    {
                        window.earlier_saves(ui, &mut pictures.borrow_mut(), true);
                    }
                    window.save_snapshots(ui);
                }),
            ]);
        });
        let root = self.game_root();
        self.save_titles.read_wanted(ui.ctx(), &root);
        if let Some(map) = &self.map_panel.map
        {
            self.saved_spots.read_wanted(ui.ctx(), &root, map);
        }
    }

    /// Draw something with the land around the places where saves were made.
    fn with_spot_pictures(&mut self, ui: &mut egui::Ui, draw: impl FnOnce(&mut Self, &mut egui::Ui, &mut Option<SpotPictures<'_>>))
    {
        let map = self.map_panel.map.clone();
        // The picture borrows the whole panel, so its tiles are out of it meanwhile.
        let mut textures = std::mem::take(&mut self.map_panel.textures);
        let is_dimmed = self.map_panel.dimmed;
        let has_land = self.has_land_to_show();
        let mut pictures = has_land.then(|| return SpotPictures::begin(ui, is_dimmed, map.as_deref(), &mut textures));
        draw(self, ui, &mut pictures);
        drop(pictures);
        textures.finish();
        self.map_panel.textures = textures;
    }

    fn more_about_saves(&mut self, ui: &mut egui::Ui)
    {
        card_group(ui, &hints::saves::MORE, |ui| {
            fold_card(Icon::Sliders, &hints::saves::POLICY, "What is copied before a launch, how many copies stay, and where").show(ui, |ui| self.save_policy(ui));
            fold_card(Icon::Search, &hints::saves::RECONSTRUCT, "Compares the date of a save with the mods that were there").show(ui, |ui| self.save_reconstruction(ui));
            // The notes are about saves, and are none themselves.
            let count = match self.save_panel.provenance.len()
            {
                0 => "Nothing was noted about them yet".to_string(),
                1 => "1 note about them".to_string(),
                notes => format!("{notes} notes about them"),
            };
            fold_card(Icon::Clock, &hints::saves::HISTORY, &count).show(ui, |ui| self.save_provenance(ui));
        });
    }

    fn saves_head(&mut self, ui: &mut egui::Ui)
    {
        let root = self.save_panel.policy.as_ref().and_then(|policy| return policy.save_root.as_ref());
        let folder = root.map_or_else(|| return "The saves of this game and their copies".to_string(), |root| return root.display().to_string());
        let copies_nothing = self.save_panel.policy.as_ref().is_some_and(|policy| return policy.mode.label() == "off");
        let no_copy = if copies_nothing { "Do nothing is chosen under Backups and save folder, so no copy would be made" } else { "" };
        page_head(ui, &hints::saves::SAVES, &folder, |ui| {
            if icon_button(ui, Icon::Reload, &hints::saves::LOOK_AGAIN).clicked()
            {
                self.refresh_saves();
            }
            if labeled_button(ui, Icon::Edit, "Save editor", Weight::Plain).explained(&hints::saves::OPEN_EDITOR).clicked()
            {
                self.reopen_save_editor();
            }
            if labeled_button(ui, Icon::Flag, "Record", Weight::Plain).explained(&hints::saves::RECORD).clicked()
            {
                self.record_saves_now();
            }
            if labeled_button(ui, Icon::Copy, "Snapshot now", Weight::Main).explained(hints::saves::SNAPSHOT_NOW.refused(no_copy)).clicked()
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
    fn set_saves_list(&mut self, ui: &mut egui::Ui, pictures: &mut Option<SpotPictures<'_>>)
    {
        let followed = self.followed_save();
        let known = KnownOfSaves { titles: &self.save_titles, spots: &self.saved_spots, followed: followed.as_ref() };
        let action = match &self.save_panel.set
        {
            None | Some(Ok(None)) => return,
            Some(Err(reason)) =>
            {
                let warning = colors(ui).warning;
                titled_card(ui, Icon::Person, &hints::saves::OF_PROFILE, |ui| {
                    ui.colored_label(warning, format!("The save set could not be read: {reason}"));
                });
                None
            }
            Some(Ok(Some(history))) =>
            {
                let mut action = None;
                titled_card(ui, Icon::Person, &hints::saves::OF_PROFILE, |ui| {
                    told(ui, &format!("The next launch of this profile puts these in the game's folder. Save set: {}", history.set));
                    match history.active()
                    {
                        Some(active) => action = revision_lines(ui, active, known, pictures),
                        None => told(ui, "Nothing was saved in it yet."),
                    }
                });
                action
            }
        };
        self.apply_save_action(action);
    }

    /// The states that the saves of this profile had, open where there is room for them.
    fn earlier_saves(&mut self, ui: &mut egui::Ui, pictures: &mut Option<SpotPictures<'_>>, is_open: bool)
    {
        let Some(Ok(Some(history))) = &self.save_panel.set else
        {
            return;
        };
        let earlier = history.others().count();
        if earlier == 0
        {
            return;
        }
        let followed = self.followed_save();
        let known = KnownOfSaves { titles: &self.save_titles, spots: &self.saved_spots, followed: followed.as_ref() };
        let mut action = None;
        let count = format!("{earlier} kept; any of them can be gone back to");
        let mut lines = |ui: &mut egui::Ui| {
            let list = LongList::new(ui, "set_history", [earlier, if is_open { FIRST_BESIDE } else { FIRST_SAVES }]);
            for revision in history.others().take(list.shown(ui))
            {
                action = revision_lines(ui, revision, known, pictures).or(action.take());
            }
            list.more_button(ui);
        };
        if is_open
        {
            titled_card(ui, Icon::Clock, &hints::saves::OF_PROFILE_BEFORE, |ui| {
                told(ui, &count);
                lines(ui);
            });
        }
        else
        {
            fold_card(Icon::Clock, &hints::saves::OF_PROFILE_BEFORE, &count).show(ui, lines);
        }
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
    fn save_slots(&mut self, ui: &mut egui::Ui, pictures: &mut Option<SpotPictures<'_>>)
    {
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
            fold_card(Icon::Saves, &hints::saves::IN_FOLDER, &about).show(ui, |ui| action = self.save_slot_lines(ui, pictures));
        }
        else
        {
            titled_card(ui, Icon::Saves, &hints::saves::IN_FOLDER, |ui| action = self.save_slot_lines(ui, pictures));
        }
        self.apply_save_action(action);
    }

    fn save_slot_lines(&self, ui: &mut egui::Ui, pictures: &mut Option<SpotPictures<'_>>) -> Option<SaveAction>
    {
        let followed = self.followed_save();
        let known = KnownOfSaves { titles: &self.save_titles, spots: &self.saved_spots, followed: followed.as_ref() };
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
        let written: Vec<u64> = self.save_panel.files.iter().map(|save| return save.mtime_unix).collect();
        list_lines(ui, |ui| {
            for save in self.save_panel.files.iter().take(list.shown(ui))
            {
                let path = PathBuf::from(&save.path);
                let place = SavePlace::File(path.clone());
                let line = SaveLine {
                    name: &save.name,
                    written_unix: save.mtime_unix,
                    has_twin: has_twin(save.mtime_unix, &written),
                    told: ago(save.mtime_unix),
                    hint: format!("Saved {}\n{}, {}", local_datetime(save.mtime_unix), save.path, human_bytes(save.size)),
                    can_edit: true,
                    earlier: None,
                    shown: &path,
                    place,
                };
                action = line.show(ui, known, pictures.as_mut()).or(action.take());
            }
        });
        list.more_button(ui);
        return action;
    }

    fn save_snapshots(&mut self, ui: &mut egui::Ui)
    {
        let mut restored = None;
        titled_card(ui, Icon::Copy, &hints::saves::SNAPSHOTS, |ui| {
            if self.save_panel.snapshots.is_empty()
            {
                told(ui, "No copy of the saves was made yet. Snapshot now makes one, and so does each launch unless that is switched off below.");
                return;
            }
            switch_line(ui, &mut self.save_panel.force_restore, "Allow overwriting newer saves").explained(&hints::saves::OVERWRITE_NEWER);
            let days = days_of(&self.save_panel.snapshots, unix_now());
            let list = LongList::new(ui, "save_snapshots", [days.len(), FIRST_DAYS]);
            for (index, (day, snapshots)) in days.iter().take(list.shown(ui)).enumerate()
            {
                let count = if snapshots.len() == 1 { "1 snapshot".to_string() } else { format!("{} snapshots", snapshots.len()) };
                let title = theme::strong(ui, format!("{day}  ·  {count}"), theme::BODY_SIZE);
                let folded = fold(title).id_salt(("snapshots_of", day)).default_open(index == 0).show_unindented(ui, |ui| {
                    restored = self.snapshot_lines(ui, snapshots).or(restored.take());
                });
                folded.header_response.explained(hints::saves::SNAPSHOT_DAY.named(day.as_str()).now(count));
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
                    return self.save_titles.of(&SavePlace::File(PathBuf::from(&save.path)), save.mtime_unix)?.line_among_others();
                });
                // How large it is is almost the same for all of them, so the hint says that.
                let size = format!("{}, {}", counted(snapshot.files, "file", "files"), human_bytes(snapshot.bytes));
                let same = is_the_same.then(|| return "nothing saved since the one before".to_string());
                let known: Vec<String> = [title, same].into_iter().flatten().collect();
                let about = if known.is_empty() { size.clone() } else { known.join("  ·  ") };
                let taken = local_datetime(snapshot.created_unix);
                let line = ListLine { icon: Icon::Copy, color, title: time_of(&taken), told: &about, is_chosen: false };
                let response = line.show(ui, |ui| {
                    if labeled_button(ui, Icon::Clock, "Restore", Weight::Plain).explained(&hints::saves::RESTORE).clicked()
                    {
                        restored = Some(snapshot.id.clone());
                    }
                });
                let saved = newest.map(|save| return format!("Its newest save is {}, from {}\n", save.name, local_datetime(save.mtime_unix)));
                let known = format!("{}{size}\n{}", saved.unwrap_or_default(), snapshot.id);
                response.explained(hints::saves::SNAPSHOT.named(format!("Snapshot of {taken}")).about(known));
            }
        });
        return restored;
    }

    fn save_policy(&mut self, ui: &mut egui::Ui)
    {
        ui.horizontal(|ui| {
            left_label(ui, &hints::saves::BEFORE_LAUNCH, POLICY_LABEL);
            ui.horizontal(|ui| {
                // Asking does the same as copying, so it stands here only where it was chosen once.
                let asks = (self.inputs.save.mode == "prompt").then_some(("prompt", &hints::saves::ASK));
                for (mode, hint) in [("snapshot", &hints::saves::COPY_SAVES), ("off", &hints::saves::DO_NOTHING)].into_iter().chain(asks)
                {
                    choice(ui, &mut self.inputs.save.mode, mode.to_string(), hint.name, None).explained(hint);
                }
            });
        });
        let typed = &mut self.inputs.save;
        for (hint, text, example) in [
            (&hints::saves::KEEP, &mut typed.retention_input, "10"),
            (&hints::saves::SAVE_FOLDER, &mut typed.root_input, "Where the game usually keeps them"),
            (&hints::saves::BACKUP_FOLDER, &mut typed.backup_dir_input, "In the folder of the game"),
        ]
        {
            ui.horizontal(|ui| {
                left_label(ui, hint, POLICY_LABEL);
                let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
                ui.add_sized(size, text_field(text).hint_text(example)).explained(hint);
            });
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            // Without a change there is nothing to save.
            if self.is_save_policy_changed()
                && labeled_button(ui, Icon::Check, "Save for this profile", Weight::Main).explained(&hints::saves::KEEP_POLICY).clicked()
            {
                self.save_profile_save_policy_from_ui();
            }
            if labeled_button(ui, Icon::Undo, "Use the general settings", Weight::Plain).explained(&hints::saves::GENERAL_POLICY).clicked()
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
            )
            .explained(&hints::saves::WHICH_SAVE);
            reconstruct = ui.button("Find out").explained(&hints::saves::FIND_OUT).clicked();
        });
        if reconstruct
        {
            self.reconstruct_from_save_input();
        }
        if let Some(summary) = &self.summaries.reconstruction
        {
            ui.monospace(summary).explained(&hints::saves::FOUND_MODS);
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
            let whole = format!("{}\n{record}", when.map(local_datetime).unwrap_or_default());
            fact_line(ui, hints::saves::HISTORY_NOTE.named(when.map(ago).unwrap_or_default()).about(whole), &what);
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
}
