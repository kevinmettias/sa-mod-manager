//! The drawer of the folders in the mods: for this profile one of them can be left out or
//! sent to another place in the game.

use crate::actions::{ProfileRootTargetEdit, ProfileRootToggle};
use crate::workspace::ProfileRootEnabledState;
use eframe::egui;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{counted, fold_card, told_line};
use super::super::profile_settings::typed_setting;
use super::super::switch::switch_line;
use super::super::super::window::ManagerWindow;
use super::{ProfileModEntry, ModInstallRootJson, ProfileRootOverride};

/// From this width on the mods stand in two columns.
const TWO_COLUMNS: f32 = 700.0;

/// A folder of a mod as this profile has it.
struct ShownFolder
{
    source: String,
    is_used: bool,
    /// Where it goes.
    target: String,
    /// Where the mod itself sends it.
    own_target: String,
}

impl ShownFolder
{
    /// The same lookup a run makes, so it is what the game gets.
    fn of(entry: &ProfileModEntry, root: &ModInstallRootJson) -> Self
    {
        let own = ProfileRootOverride::for_root(&entry.root_overrides, &root.source);
        return Self {
            source: root.source.clone(),
            is_used: own.and_then(|own| return own.enabled).unwrap_or(root.enabled),
            target: own.and_then(|own| return own.target.clone()).unwrap_or_else(|| return root.target.clone()),
            own_target: root.target.clone(),
        };
    }

    fn is_sent_elsewhere(&self) -> bool
    {
        return self.target != self.own_target;
    }
}

/// A place in the game in words: a single point stands for the game's own folder.
fn place_in_words(target: &str) -> &str
{
    return if matches!(target, "" | ".") { "the game's own folder" } else { target };
}

/// `2 folders, 1 left out`, or where the only one goes.
fn folders_in_words(folders: &[ShownFolder]) -> String
{
    if let [only] = folders
    {
        return match (only.is_used, only.is_sent_elsewhere())
        {
            (false, _) => "Left out".to_string(),
            (true, true) => format!("Sent to {}", place_in_words(&only.target)),
            (true, false) => format!("Goes to {}", place_in_words(&only.target)),
        };
    }
    let left_out = folders.iter().filter(|folder| return !folder.is_used).count();
    let elsewhere = folders.iter().filter(|folder| return folder.is_used && folder.is_sent_elsewhere()).count();
    let mut words = vec![counted(folders.len(), "folder", "folders")];
    words.extend((left_out > 0).then(|| return format!("{left_out} left out")));
    words.extend((elsewhere > 0).then(|| return format!("{elsewhere} sent elsewhere")));
    return words.join(", ");
}

impl ManagerWindow
{
    pub(super) fn folders_drawer(&mut self, ui: &mut egui::Ui, entries: &[ProfileModEntry])
    {
        let mods = &self.state.mods;
        let folders_of = |entry: &ProfileModEntry| {
            let item = mods.iter().find(|item| return item.config.id == entry.id);
            let roots = item.iter().flat_map(|item| return &item.config.install_roots);
            return roots.map(|root| return ShownFolder::of(entry, root)).collect::<Vec<_>>();
        };
        let with_folders: Vec<(String, Vec<ShownFolder>)> =
            entries.iter().map(|entry| return (entry.id.clone(), folders_of(entry))).filter(|(_, folders)| return !folders.is_empty()).collect();
        if with_folders.is_empty()
        {
            told_line(ui, "No mod of this profile has folders of its own.").explained(&hints::mods::ONE_PROFILE_ONLY);
            return;
        }
        told_line(ui, "Leave a folder of a mod out, or send it elsewhere, for this profile only.").explained(&hints::mods::ONE_PROFILE_ONLY);
        if ui.available_width() < TWO_COLUMNS
        {
            for (id, folders) in &with_folders
            {
                self.folders_card(ui, id, folders);
            }
            return;
        }
        ui.columns_const(|[left, right]| {
            for (index, (id, folders)) in with_folders.iter().enumerate()
            {
                let column = if index.is_multiple_of(2) { &mut *left } else { &mut *right };
                self.folders_card(column, id, folders);
            }
        });
    }

    /// One mod, which opens to its folders.
    fn folders_card(&mut self, ui: &mut egui::Ui, id: &str, folders: &[ShownFolder])
    {
        let (title, told) = (self.title_of_mod(id), folders_in_words(folders));
        fold_card(Icon::Folder, hints::mods::MODS_FOLDERS.named(title.as_str()), &told).keyed(id).show(ui, |ui| {
            for folder in folders
            {
                self.folder_lines(ui, id, folder);
            }
        });
    }

    /// Whether a folder is used, and where it goes.
    fn folder_lines(&mut self, ui: &mut egui::Ui, id: &str, folder: &ShownFolder)
    {
        let mut is_used = folder.is_used;
        let name = if matches!(folder.source.as_str(), "" | ".") { "The whole mod" } else { folder.source.as_str() };
        let now = if is_used { "It goes into the game" } else { "It is left out" };
        if switch_line(ui, &mut is_used, name).explained(hints::mods::USE_FOLDER.named(name).now(now)).changed()
        {
            let state = ProfileRootEnabledState::from_bool(is_used);
            self.set_profile_root_enabled(ProfileRootToggle { mod_id: id, source: &folder.source, state });
        }
        if !folder.is_used
        {
            return;
        }
        let key = format!("{}/{id}#{}", self.selected_profile, folder.source);
        let typed = self.profile_panel.root_target_edits.entry(key.clone()).or_insert_with(|| return folder.target.clone());
        let words = [&hints::mods::FOLDER_TARGET, &hints::mods::RETARGET];
        let mut wanted = typed_setting(ui, words, typed, [&folder.target, "The game's own folder"]).then(|| return typed.clone());
        if folder.is_sent_elsewhere()
            && labeled_button(ui, Icon::Undo, hints::mods::FOLDER_BACK.name, Weight::Plain).explained(hints::mods::FOLDER_BACK.now(place_in_words(&folder.own_target))).clicked()
        {
            wanted = Some(folder.own_target.clone());
        }
        if let Some(target) = wanted
        {
            self.save_profile_root_target(ProfileRootTargetEdit { mod_id: id, source: &folder.source, target: &target });
            self.profile_panel.root_target_edits.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_mod_says_what_is_other_for_this_profile()
    {
        let folder = |is_used: bool, target: &str| {
            return ShownFolder { source: "data".to_string(), is_used, target: target.to_string(), own_target: "models".to_string() };
        };
        assert_eq!(folders_in_words(&[folder(true, "models")]), "Goes to models");
        assert_eq!(folders_in_words(&[folder(true, ".")]), "Sent to the game's own folder");
        assert_eq!(folders_in_words(&[folder(false, "models")]), "Left out");
        assert_eq!(folders_in_words(&[folder(true, "models"), folder(true, "audio"), folder(false, "audio")]), "3 folders, 1 left out, 1 sent elsewhere");
    }
}
