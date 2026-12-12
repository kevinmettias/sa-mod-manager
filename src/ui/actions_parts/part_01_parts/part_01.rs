use crate::planning::{readme_copy_install_root, ReadmeCopyInstallRoot};
use crate::prelude::*;
use crate::ui::san_andreas_mod_ui::UiUpdateBadge;
const MILLISECONDS_PER_SECOND: u64 = 1000;
const README_ACCEPT_MAX_BYTES: u64 = 64 * 1024;
const RUN_OUTCOME_JOURNAL_MAX_BYTES: u64 = 64 * 1024 * 1024;
const MAX_MOD_DETAILS_READMES: usize = 12;
/// How many of a mod's content targets the details window lists for copying.
const MOD_COMPOSE_TARGETS_LIMIT: usize = 200;
#[cfg(test)]
const TEST_PID: u32 = 1234;
#[cfg(test)]
const TEST_PENDING_PID: u32 = 42;
#[cfg(test)]
const OTHER_TEST_PID: u32 = 99;
use crate::workspace::{ProfileCopyRequest, ProfileModSelection, ProfileRenameRequest, ProfileRootSelector, append_mod_config_install_root};
use eframe::egui;

use super::san_andreas_mod_ui::{
    ActiveRun, ConfirmAction, LaunchSaveSet, ManagedBackend, ManagedLaunchOutcome,
    ManagedLaunchReport, ManagedLaunchRequest, ModDetailsEdits, ModDetailsTab, ModDetailsView,
    NativeLaunchSettings, PendingConfirm, PendingRunRecord, PendingRunStatus,
    PendingVaultChoice, ReadmeProposal, ReadmeProposalState, SanAndreasModUi, SteamHandoff,
    TaskResult, VaultBackend, export_telemetry_summary,
};

pub(super) enum ContentFocus
{
    AllFiles,
    ConflictsOnly,
}

pub(super) struct ModCategoryToggle<'a>
{
    pub(super) mod_id: &'a str,
    pub(super) category: &'a str,
}

impl SanAndreasModUi
{
    pub(super) fn export_telemetry(&mut self)
    {
        match export_telemetry_summary(&self.game_root(), &self.telemetry)
        {
            Ok(path) => self.status = format!("exported telemetry: {}", path.display()),
            Err(err) => self.status = err.to_string(),
        }
    }
}

impl SanAndreasModUi
{
    pub(super) fn browse_game_folder(&mut self)
    {
        let mut dialog = rfd::FileDialog::new().set_title("Select a game install folder");
        let current = self.game_root();
        if current.is_dir()
        {
            dialog = dialog.set_directory(&current);
        }
        if let Some(path) = dialog.pick_folder()
        {
            self.inputs.game_root = path.display().to_string();
            // A folder that is already registered becomes the registry's
            // last-used install, so CLI runs resolve the same root.
            let selected = self.inputs.game_root.clone();
            if let Some(instance) = load_instances()
                .into_iter()
                .find(|instance| instance.root.eq_ignore_ascii_case(&selected))
            {
                mark_instance_used(&instance.id);
            }
            self.refresh();
        }
    }

    pub(super) fn browse_package_file(&mut self)
    {
        let dialog = rfd::FileDialog::new()
            .set_title("Select a mod package")
            .add_filter("Mod packages", &["zip", "wrap", "7z", "rar"]);
        if let Some(path) = dialog.pick_file()
        {
            self.set_import_path(path);
        }
    }

    pub(super) fn browse_package_folder(&mut self)
    {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Select a mod folder")
            .pick_folder()
        {
            self.set_import_path(path);
        }
    }

    /// Drop analysis results tied to a previously reviewed package. Called
    /// whenever the package path changes so a stale proposal can never be applied
    /// to a different package's config.
    pub(super) fn clear_readme_review(&mut self)
    {
        self.readme_proposals.clear();
        self.summaries.analysis = None;
    }

    /// Route a path dropped onto the window: a real GTA install folder fills the
    /// game-folder field; anything else fills the package field and jumps to Import.
    pub(super) fn handle_dropped_path(&mut self, path: PathBuf)
    {
        let dropped_path_is_game_folder = game_executable_path(&path).is_some();
        if path.is_dir() && dropped_path_is_game_folder
        {
            self.inputs.game_root = path.display().to_string();
            self.status = format!("set game folder: {}", path.display());
            self.refresh();
        }
        else
        {
            let display = path.display().to_string();
            self.set_import_path(path);
            self.status = format!("loaded package: {display}");
        }
    }

    fn set_import_path(&mut self, path: PathBuf)
    {
        self.inputs.import_path = path.display().to_string();
        self.clear_readme_review();
        self.tab = crate::ui::state::UiTab::Import;
    }
}

impl SanAndreasModUi
{
    pub(super) fn initialize_state(&mut self)
    {
        self.run_action("initialized manager state", |game_root| {
            init_state(game_root)
        });
    }
}

impl SanAndreasModUi
{
    pub(super) fn add_mod_to_profile(&mut self, mod_id: &str)
    {
        let config_path = self
            .game_root()
            .join(".sa-mod-manager")
            .join("mods")
            .join(mod_id)
            .join("mod.json");
        let profile = self.selected_profile.to_owned();
        self.run_action("added mod to profile", |game_root| {
            add_mod_to_profile_json(game_root, &profile, &config_path)
        });
    }
}

impl SanAndreasModUi
{
    pub(super) fn set_mod_activation(&mut self, mod_id: &str, activation: ProfileModActivation)
    {
        let profile = self.selected_profile.to_owned();
        let mod_id = mod_id.to_string();
        self.run_action("updated mod toggle", |game_root| {
            set_profile_mod_activation(game_root, ProfileModSelection { profile_name: &profile, mod_id: &mod_id }, activation)
        });
    }
}

impl SanAndreasModUi
{
    /// Persist a full drag/button/index reorder of the profile's mods in one
    /// write, then reload so the list reflects the new positions immediately.
    pub(super) fn reorder_profile_mods(&mut self, ordered_ids: Vec<String>)
    {
        let profile = self.selected_profile.to_owned();
        self.run_action("updated load order", move |game_root| {
            set_profile_mod_order_list(game_root, &profile, &ordered_ids)
        });
    }
}
include!("part_01_impl_01.rs");
include!("part_01_impl_02.rs");
include!("part_01_impl_03.rs");
include!("part_01_impl_04.rs");
include!("part_01_impl_05.rs");
include!("part_01_impl_06.rs");
include!("part_01_impl_07.rs");
include!("part_01_impl_08.rs");
include!("part_01_impl_09.rs");
include!("part_01_impl_10.rs");
include!("part_01_impl_11.rs");
include!("part_01_impl_12.rs");
include!("part_01_impl_13.rs");
include!("part_01_impl_14.rs");
include!("part_01_impl_15.rs");
include!("part_01_impl_16.rs");
include!("part_01_impl_17.rs");
include!("part_01_impl_18.rs");
include!("part_01_impl_19.rs");

impl SanAndreasModUi
{
    pub(super) fn remove_mod_from_profile(&mut self, mod_id: &str)
    {
        let profile = self.selected_profile.to_owned();
        let mod_id = mod_id.to_string();
        self.run_action("removed mod from profile", |game_root| {
            remove_mod_from_profile_json(game_root, ProfileModSelection { profile_name: &profile, mod_id: &mod_id })
        });
    }
}

/// External-tool step paths shared by more than one enabled mod in the selected
/// profile, keyed by lowercase package path so the Steps tab can mark a mod's
/// own steps that collide with another mod.
fn manual_step_peer_map(ui: &SanAndreasModUi) -> BTreeMap<String, Vec<String>>
{
    let Ok(collisions) = collect_manual_step_collisions(&ui.game_root(), &ui.selected_profile)
    else {
        return BTreeMap::new();
    };
    return collisions
        .into_iter()
        .map(|collision| (collision.path.to_ascii_lowercase(), collision.providers))
        .collect();
}

// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order
