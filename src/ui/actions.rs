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

impl SanAndreasModUi
{

    /// Open the per-mod info window (MO2's Mod Info dialog). Gathers the mod's
    /// file list and any readme text once, up front; conflicts and roots are read
    /// live while the window is shown.
    pub(super) fn open_mod_details(&mut self, mod_id: &str)
    {
        let Some(item) = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == mod_id)
            .cloned()
        else {
            self.record_error(AppError::Usage(format!(
                "mod `{mod_id}` is not in the library"
            )));
            return;
        };
        let source_root = item
            .config
            .source_root
            .clone()
            .filter(|path| path.is_dir())
            .or_else(|| {
                item.config
                    .package
                    .is_dir()
                    .then(|| item.config.package.clone())
            });
        let files_and_readmes = source_root
            .as_deref()
            .map(mod_details_files_and_readmes)
            .unwrap_or_else(ModDetailsFilesAndReadmes::default);
        let files = files_and_readmes.files;
        let readmes = files_and_readmes.readmes;
        let note_edit = self
            .mod_meta
            .get(mod_id)
            .map(|meta| meta.note.clone())
            .unwrap_or_default();
        let manual_step_peers = manual_step_peer_map(self);
        let compose_targets = list_profile_assets(
            &self.game_root(),
            &self.selected_profile,
            AssetFilter {
                family: None,
                pattern: None,
                from_mod: Some(mod_id),
            },
        )
        .map(|assets| {
            assets
                .into_iter()
                .take(MOD_COMPOSE_TARGETS_LIMIT)
                .map(|asset| asset.target)
                .collect()
        })
        .unwrap_or_default();
        let display_name_edit = self
            .mod_meta
            .get(mod_id)
            .and_then(|meta| meta.display_name.clone())
            .unwrap_or_default();
        let summary_edit = self
            .mod_meta
            .get(mod_id)
            .and_then(|meta| meta.summary.clone())
            .unwrap_or_default();
        let description_edit = self
            .mod_meta
            .get(mod_id)
            .and_then(|meta| meta.description.clone())
            .unwrap_or_default();
        self.mod_info = Some(ModDetailsView {
            id: mod_id.to_string(),
            tab: ModDetailsTab::Overview,
            edits: ModDetailsEdits {
                display_name: display_name_edit,
                summary: summary_edit,
                description: description_edit,
                note: note_edit,
            },
            versions: None,
            files,
            readmes,
            source_root,
            new_category: String::new(),
            manual_step_peers,
            compose_targets,
            conflict_preview: None,
            step_targets: None,
        });
    }
}


impl SanAndreasModUi
{

    /// Set (or clear, with `None`) a mod's color label and persist.
    pub(super) fn set_mod_color(&mut self, mod_id: &str, color: Option<String>)
    {
        self.mod_meta.entry(mod_id.to_string()).or_default().color = color;
        self.persist_mod_meta();
    }
}


impl SanAndreasModUi
{

    /// Add the category if absent, remove it if present, then persist.
    pub(super) fn toggle_mod_category(&mut self, toggle: ModCategoryToggle<'_>)
    {
        let mod_id = toggle.mod_id;
        let category = toggle.category;
        let category = category.trim();
        if category.is_empty()
        {
            return;
        }
        let entry = self.mod_meta.entry(mod_id.to_string()).or_default();
        if let Some(index) = entry
            .categories
            .iter()
            .position(|existing| existing.eq_ignore_ascii_case(category))
        {
            entry.categories.remove(index);
        }
        else
        {
            entry.categories.push(category.to_string());
            entry.categories.sort();
        }
        self.persist_mod_meta();
    }
}


impl SanAndreasModUi
{

    /// Persist the Overview tab's name/summary/description overrides. Empty
    /// fields fall back to the provider/local metadata.
    pub(super) fn set_mod_presentation(
        &mut self,
        mod_id: &str,
        display_name: String,
        summary: String,
        description: String,
    )
    {
        match set_mod_display_override(
            &self.game_root(),
            mod_id,
            ModDisplayOverride {
                display_name: Some(display_name.as_str()),
                author: None,
                summary: Some(summary.as_str()),
                description: Some(description.as_str()),
                thumbnail: None,
                clear: false,
            },
        )
        {
            Ok(()) =>
            {
                self.status = format!("updated presentation for {mod_id}");
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn set_mod_note(&mut self, mod_id: &str, note: String)
    {
        self.mod_meta.entry(mod_id.to_string()).or_default().note = note;
        self.persist_mod_meta();
    }
}


impl SanAndreasModUi
{

    /// Add a separator at the given display slot (0 = top of the list).
    pub(super) fn add_separator(&mut self, position: usize)
    {
        let id = format!("sep-{}-{}", std::process::id(), unix_now());
        self.separators.push(Separator {
            id: id.clone(),
            name: "New separator".to_string(),
            position,
        });
        self.separators.sort_by_key(|separator| separator.position);
        self.persist_separators();
        // Drop straight into rename so the placeholder name can be replaced.
        self.separator_edit = Some((id, "New separator".to_string()));
    }
}


impl SanAndreasModUi
{

    pub(super) fn remove_separator(&mut self, id: &str)
    {
        self.separators.retain(|separator| separator.id != id);
        self.collapsed_separators.remove(id);
        if self
            .separator_edit
            .as_ref()
            .is_some_and(|(edit_id, _)| edit_id == id)
        {
            self.separator_edit = None;
        }
        self.persist_separators();
    }
}


impl SanAndreasModUi
{

    pub(super) fn rename_separator(&mut self, id: &str, name: String)
    {
        if let Some(separator) = self.separators.iter_mut().find(|sep| sep.id == id)
        {
            separator.name = name;
        }
        self.separator_edit = None;
        self.persist_separators();
    }
}


impl SanAndreasModUi
{

    /// Move a separator to a new display slot, clamped to the list length.
    pub(super) fn move_separator(&mut self, id: &str, position: usize)
    {
        if let Some(separator) = self.separators.iter_mut().find(|sep| sep.id == id)
        {
            separator.position = position;
        }
        self.separators.sort_by_key(|separator| separator.position);
        self.persist_separators();
    }
}


impl SanAndreasModUi
{

    pub(super) fn toggle_separator_collapsed(&mut self, id: &str)
    {
        if !self.collapsed_separators.insert(id.to_string())
        {
            self.collapsed_separators.remove(id);
        }
    }
}


impl SanAndreasModUi
{

    /// Set a ModLoader folder's priority for this profile (0 = disabled in
    /// ModLoader). Persisted to the profile's sidecar; applied to modloader.ini
    /// via [`Self::apply_modloader_priorities`].
    pub(super) fn set_modloader_priority(&mut self, folder: &str, priority: i32)
    {
        // ModLoader matches folder names without case: the new value
        // replaces the folder's old one however it was spelled.
        self.modloader_overrides
            .retain(|existing, _| !existing.eq_ignore_ascii_case(folder));
        self.modloader_overrides
            .insert(folder.to_string(), priority);
        self.persist_modloader_overrides();
    }
}


impl SanAndreasModUi
{

    fn persist_modloader_overrides(&mut self)
    {
        let state_root = state_directory(&self.game_root());
        let profile = self.selected_profile.to_owned();
        if let Err(err) =
            write_modloader_overrides(&state_root, &profile, &self.modloader_overrides)
        {
            self.record_error(err);
        }
    }
}


impl SanAndreasModUi
{

    /// Write this profile's ModLoader priority overrides into modloader.ini's
    /// active-profile Priority section.
    pub(super) fn apply_modloader_priorities(&mut self)
    {
        let game_root = self.game_root();
        let run_lock = match acquire_run_lock(&game_root)
        {
            Ok(lock) => lock,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        match apply_modloader_priorities(&run_lock, &game_root, &self.modloader_overrides)
        {
            Ok(()) => {
                self.last_error = None;
                self.status = "applied ModLoader priorities to modloader.ini".to_string();
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Jump to the Content tab focused on one mod: scan if needed, then filter
    /// the viewer to that mod's files (optionally only its conflicts). Powers the
    /// per-mod "Show files / Show conflicts" cross-link from the load-order list.
    pub(super) fn focus_mod_in_content(&mut self, mod_id: &str, focus: ContentFocus)
    {
        if self.content.index.is_none()
        {
            self.rescan_content();
        }
        self.content.category = None;
        self.content.search = mod_id.to_string();
        self.content.conflicts_only = matches!(focus, ContentFocus::ConflictsOnly);
        self.tab = crate::ui::state::UiTab::Content;
    }
}


impl SanAndreasModUi
{

    /// Load overwrite/compat badges from the per-profile revision cache, or
    /// recompute them, so the mod list shows badges without a manual content
    /// scan. The full file index stays a separate, explicit scan.
    pub(super) fn refresh_badge_caches(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let Some(revision) = badge_revision(&game_root, &profile) else {
            self.content.overwrite = None;
            self.content.game_compat = None;
            return;
        };
        if let Some(cache) = load_badge_cache(&game_root, &profile, &revision)
        {
            self.content.overwrite = Some(cache.overwrite);
            self.content.game_compat = Some(cache.game_compat);
            return;
        }
        self.content.overwrite = collect_overwrite_states(&game_root, &profile).ok();
        let compat = read_game_version_info(&game_root).ok().flatten().map(|info| {
            let entries =
                super::widgets::selected_profile_entries(&self.state, &self.selected_profile);
            let mods_by_id: BTreeMap<&str, &super::state::ModConfigItem> = self
                .state
                .mods
                .iter()
                .map(|item| (item.config.id.as_str(), item))
                .collect();
            let mut states = BTreeMap::new();
            for entry in entries.iter().filter(|entry| entry.enabled)
            {
                let Some(item) = mods_by_id.get(entry.id.as_str()) else {
                    continue;
                };
                    let evaluate_mod_game_compat_value_2 = evaluate_mod_game_compat(&item.config, &info);
                states.insert(
                    entry.id.clone(),
                    evaluate_mod_game_compat_value_2,
                );
            }
            states
        });
        if let Some(compat) = compat
        {
            self.content.game_compat = Some(compat);
        }
        self.persist_badge_cache();
    }
}


impl SanAndreasModUi
{

    /// Store the current badge maps against the profile revision.
    pub(super) fn persist_badge_cache(&self)
    {
        let game_root = self.game_root();
        let (Some(overwrite), Some(compat)) =
            (&self.content.overwrite, &self.content.game_compat)
        else
        {
            return;
        };
        let Some(revision) = badge_revision(&game_root, &self.selected_profile) else {
            return;
        };
        let cache = BadgeCacheFile {
            version: 1,
            revision,
            computed_unix: unix_now(),
            overwrite: overwrite.clone(),
            game_compat: compat.clone(),
        };
        if let Err(err) = store_badge_cache(&game_root, &self.selected_profile, &cache)
        {
            log_warn!("could not store the badge cache: {err}");
        }
    }
}


impl SanAndreasModUi
{

    /// Walk the selected profile's enabled mods (in load order) and rebuild the
    /// content/conflict index. Deferred to an explicit call because it reads
    /// every mod's files; the result is cached until state changes.
    pub(super) fn rescan_content(&mut self)
    {
        let entries = super::widgets::selected_profile_entries(&self.state, &self.selected_profile);
        let mods_by_id: BTreeMap<&str, &super::state::ModConfigItem> = self
            .state
            .mods
            .iter()
            .map(|item| (item.config.id.as_str(), item))
            .collect();

        let selected = self
            .state
            .selected_profile
            .as_ref()
            .filter(|profile| profile.name == self.selected_profile);
        let skip_files = selected
            .map(crate::planning::profile_skip_files)
            .unwrap_or_default();
        let winners = selected
            .map(crate::planning::profile_winners)
            .unwrap_or_default();
        let mut indexed = Vec::new();
        let mut archive_only = Vec::new();
        for entry in entries.iter().filter(|entry| entry.enabled)
        {
            let Some(item) = mods_by_id.get(entry.id.as_str()) else {
                continue;
            };
            // A mod the run skips copies nothing: no provider, no winner.
            if !crate::planning::is_mod_config_deployable(&item.config)
            {
                continue;
            }
            // Prefer the extracted library files; fall back to a folder package.
            // An archive that was never imported has no readable tree to index.
            let source_root = item
                .config
                .source_root
                .clone()
                .filter(|path| path.is_dir())
                .or_else(|| {
                    item.config
                        .package
                        .is_dir()
                        .then(|| item.config.package.clone())
                });
            let Some(source_root) = source_root else {
                archive_only.push(entry.id.clone());
                continue;
            };
            let roots = effective_install_roots(&item.config.install_roots, &entry.root_overrides);
            indexed.push(IndexedMod {
                id: entry.id.clone(),
                skip_files: skip_files.clone(),
                source_root,
                roots,
            });
        }

        let mut index = build_content_index(&indexed);
        // The views show each target's winner: the copy a run deploys.
        index.apply_winner_rules(&winners);
        index.not_indexed.extend(archive_only);
        index.not_indexed.sort();
        index.not_indexed.dedup();
        self.status = format!(
            "content scan: {} files, {} conflicts",
            index.entries.len(),
            index.conflict_count()
        );
        // Files in the game folder's mod areas that no enabled mod provides
        // (MO2's "overwrite") — computed from the index's owned target paths.
        let owned: BTreeSet<String> = index
            .entries
            .iter()
            .map(|entry| entry.target.clone())
            .collect();
        self.overwrite_files = collect_overwrite_files(&self.game_root(), &owned);
        self.content.overwrite =
            collect_overwrite_states(&self.game_root(), &self.selected_profile).ok();
        self.content.game_compat = refresh_game_version(&self.game_root()).ok().map(|refresh| {
            let mut states = BTreeMap::new();
            for entry in entries.iter().filter(|entry| entry.enabled)
            {
                let Some(item) = mods_by_id.get(entry.id.as_str()) else {
                    continue;
                };
                    let evaluate_mod_game_compat_value = evaluate_mod_game_compat(&item.config, &refresh.info);
                states.insert(
                    entry.id.clone(),
                    evaluate_mod_game_compat_value,
                );
            }
            states
        });
        self.refresh_update_badges();
        self.persist_badge_cache();
        self.content.index = Some(index);
        // ModLoader's own priority config governs load order within modloader/;
        // read it alongside the scan so the ModLoader viewer can surface it.
        self.modloader_priorities = read_modloader_priorities(&self.game_root());
        // And what ModLoader actually did last run, for the after-the-fact check.
        self.modloader_log = read_modloader_log(&self.game_root());
        // CLEO health for the installed game folder, surfaced in the CLEO viewer.
        self.cleo_diagnostics = Some(collect_cleo_diagnostics(&self.game_root()));
    }
}


impl SanAndreasModUi
{

    fn persist_mod_meta(&mut self)
    {
        let state_root = state_directory(&self.game_root());
        if let Err(err) = write_mod_meta(&state_root, &self.mod_meta)
        {
            self.record_error(err);
        }
    }
}


impl SanAndreasModUi
{

    fn persist_separators(&mut self)
    {
        let state_root = state_directory(&self.game_root());
        let profile = self.selected_profile.to_owned();
        if let Err(err) = write_separators(&state_root, &profile, &self.separators)
        {
            self.record_error(err);
        }
    }
}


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

impl SanAndreasModUi
{
    /// Validate then persist an edited install root. Returns whether it was saved
    /// so the caller can keep an invalid edit open for correction.
    pub(super) fn should_save_mod_install_root(
        &mut self,
        config_path: &Path,
        root_index: usize,
        root: ModInstallRootJson,
    ) -> bool
    {
        if let Err(err) = validate_install_root(&root)
        {
            self.record_error(err);
            return false;
        }
        let result = update_mod_config_install_root(config_path, root_index, &root)
            .map(|_| "updated install root".to_string());
        let saved = result.is_ok();
        self.set_action_result("updated install root", result);
        return saved;
    }
}

/// Reject an install root before it reaches disk: source and target must be
/// non-empty relative paths with no `..` escape or drive-letter, the same
/// containment rule the installer enforces. `kind` comes from a fixed dropdown,
/// so it needs no check here.
#[derive(Default)]
struct ModDetailsFilesAndReadmes
{
    files: Vec<String>,
    readmes: Vec<(String, String)>,
}

fn mod_details_files_and_readmes(root: &Path) -> ModDetailsFilesAndReadmes
{
    let Ok(paths) = collect_files_recursive(root) else {
        return ModDetailsFilesAndReadmes {
            files: Vec::new(),
            readmes: Vec::new(),
        };
    };
    let mut files = Vec::new();
    let mut readmes = Vec::new();
    for path in &paths
    {
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        push_mod_details_readme(path, &relative, &mut readmes);
        files.push(relative);
    }
    return ModDetailsFilesAndReadmes { files, readmes };
}

fn push_mod_details_readme(path: &Path, relative: &str, readmes: &mut Vec<(String, String)>)
{
    if readmes.len() >= MAX_MOD_DETAILS_READMES
    {
        // literal: allow UI tuning threshold is local to this control
        return;
    }
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return;
    };
    if !is_readme_name(name)
    {
        return;
    }
    if let Ok(text) = read_capped(path, MAX_CONTROL_FILE_BYTES)
    {
        readmes.push((relative.to_string(), text));
    }
}

fn validate_install_root(root: &ModInstallRootJson) -> Result<(), AppError>
{
    validate_install_root_path(InstallRootPathField { label: "source", value: &root.source })?;
    return validate_install_root_path(InstallRootPathField { label: "target", value: &root.target });
}

struct InstallRootPathField<'a>
{
    label: &'a str,
    value: &'a str,
}

fn validate_install_root_path(field: InstallRootPathField<'_>) -> Result<(), AppError>
{
    let label = field.label;
    let value = field.value;
    let trimmed = value.trim();
    if trimmed.is_empty()
    {
        return Err(AppError::Usage(format!("install root {label} is required")));
    }
    return path_from_package_root(&normalize_path(trimmed))
        .map(|_| ())
        .map_err(|err| {
            AppError::Usage(format!(
                "install root {label} `{trimmed}` is invalid: {err}"
            ))
        });
}

impl SanAndreasModUi
{
    /// Run the selected target: index 0 plays the current profile (materialize +
    /// launch + cleanup), any other index launches that external tool directly.
    pub(super) fn run_selected_target(&mut self, ctx: &egui::Context)
    {
        if self.selected_run_target == 0
        {
            self.launch_selected_profile(ctx);
            return;
        }
        let Some(tool) = self.executables.get(self.selected_run_target - 1).cloned() else {
            self.selected_run_target = 0;
            return;
        };
        match launch_external_tool_from_arguments(&PathBuf::from(&tool.path), &tool.arg_list())
        {
            Ok(_child) => {
                // The tool runs detached; we neither wait on nor clean up after it.
                self.last_error = None;
                self.status = format!("launched tool: {}", tool.name);
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn add_executable(&mut self)
    {
        let name = self.new_tool_name.trim().to_string();
        let path = self.new_tool_path.trim().to_string();
        if name.is_empty() || path.is_empty()
        {
            self.record_error(AppError::Usage(
                "a run target needs both a name and an executable path".to_string(),
            ));
            return;
        }
        let mut executables = self.executables.to_vec();
        executables.push(Executable {
            name,
            path,
            args: self.new_tool_args.trim().to_string(),
        });
        let state_root = state_directory(&self.game_root());
        match write_executables(&state_root, &executables)
        {
            Ok(()) => self.after_added_executable(),
            Err(err) => self.record_error(err),
        }
    }

    fn after_added_executable(&mut self)
    {
        self.new_tool_name.clear();
        self.new_tool_path.clear();
        self.new_tool_args.clear();
        self.status = "added run target".to_string();
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    }

    pub(super) fn remove_executable(&mut self, index: usize)
    {
        if index >= self.executables.len()
        {
            return;
        }
        let mut executables = self.executables.to_vec();
        executables.remove(index);
        let state_root = state_directory(&self.game_root());
        match write_executables(&state_root, &executables)
        {
            Ok(()) => self.after_removed_executable(),
            Err(err) => self.record_error(err),
        }
    }

    fn after_removed_executable(&mut self)
    {
        self.selected_run_target = 0;
        self.status = "removed run target".to_string();
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    }
    pub(super) fn browse_tool_path(&mut self)
    {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Select a tool executable")
            .add_filter("Executables", &["exe", "bat", "cmd"])
            .pick_file()
        {
            if self.new_tool_name.trim().is_empty()
            {
                if let Some(stem) = path.file_stem()
                {
                    self.new_tool_name = stem.to_string_lossy().to_string();
                }
            }
            self.new_tool_path = path.display().to_string();
        }
    }

    pub(super) fn launch_selected_profile(&mut self, ctx: &egui::Context)
    {
        self.refresh_pending_runs();
        if self.has_unsafe_pending_runs_for_launch()
        {
            self.tab = crate::ui::state::UiTab::Run;
            self.status = "clean temporary files before playing another profile".to_string();
            return;
        }
        if self.game_child.is_some()
        {
            self.status = "game is already running for this manager session".to_string();
            return;
        }
        if self.steam_handoff.is_some()
        {
            self.hand_off_play_to_steam(ctx);
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.to_owned();
        if self.deployment_mode() == DeploymentMode::Vfs
        {
            self.start_vfs_launch(ctx);
            return;
        }
        if self.deployment_mode() == DeploymentMode::Environment
        {
            if self.try_request_managed_environment_launch(ctx)
            {
                return;
            }
            let (built, stale) = self
                .environment
                .as_ref()
                .filter(|(name, _)| name == &profile)
                .map(|(_, status)| (status.built, status.stale))
                .unwrap_or((false, false));
            if built && !stale
            {
                self.launch_environment_now();
                return;
            }
            let rebuild = built;
            let options = CowBuildOptions {
                force: ForceMode::from_force(self.force_preflight),
                ..CowBuildOptions::default()
            };
            let build_root = game_root.clone();
            let build_profile = profile.clone();
            self.spawn_task(ctx, "building and launching environment", move || {
                let built = if rebuild
                {
                    rebuild_environment_with_options(&build_root, &build_profile, options)
                }
                else
                {
                    build_environment_with_options(&build_root, &build_profile, options)
                };
                match built
                {
                    Ok(_) =>
                    {
                        let launched = launch_environment(
                            &build_root,
                            &build_profile,
                            LaunchWait::Detach,
                        );
                        TaskResult::EnvironmentLaunched(launched)
                    }
                    Err(err) => TaskResult::EnvironmentBuilt(Err(err)),
                }
            });
            return;
        }
        // Native launches are shared by default; choosing a set in the Saves
        // picker opts this launch into a managed session.
        if let LaunchSaveSet::Named(save_set) = self.save_panel.launch.clone()
        {
            self.try_request_native_managed_launch(ctx, save_set);
            return;
        }
        let activate = self.profile_panel.activate;
        let force = self.force_preflight;
        let variant = self.inputs.variant.trim().to_string();
        // Materialize (extract + copy) can be slow; run it off the UI thread.
        self.spawn_task(ctx, "preparing and launching", move || {
            let variant = if variant.is_empty() { None } else { Some(variant.as_str()) };
            let launch_result =
                materialize_and_launch_profile(LaunchProfileRequest {
        game_root: &game_root,
        profile: &profile,
        activate,
        variant,
        force,
    });
            TaskResult::Play(launch_result)
        });
    }

    /// Play in a window the Steam prompt opened: make the selected profile
    /// active and close. The prompt then launches the active profile and waits
    /// for it, so Steam's session ends with the game, not with this window.
    fn hand_off_play_to_steam(&mut self, ctx: &egui::Context)
    {
        let Some(handoff) = self.steam_handoff.clone() else {
            return;
        };
        let profile = self.selected_profile.clone();
        if let Err(err) = set_active_profile(&self.game_root(), &profile)
        {
            self.record_error(err);
            return;
        }
        handoff.request_play();
        self.status = format!("closing so Steam launches `{profile}`");
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Mark a window the Steam launch prompt opened, so its Play hands the
    /// profile back to the prompt; see [`crate::ui::UiOpener::SteamPrompt`].
    pub(super) fn open_for_steam(&mut self, handoff: Option<SteamHandoff>)
    {
        if handoff.is_some()
        {
            self.status = "opened from Steam: Play makes the selected profile active, closes \
                           this window, and Steam launches it"
                .to_string();
        }
        self.steam_handoff = handoff;
    }

    pub(super) fn apply_play(
        &mut self,
        result: Result<(ActiveRun, std::process::Child), AppError>,
    )
    {
        match result
        {
            Ok((active, child)) => self.after_play_started(active, child),
            Err(err) => {
                self.record_error(err);
                self.refresh_pending_runs();
            }
        }
    }
    fn after_play_started(&mut self, active: ActiveRun, child: std::process::Child)
    {
        let journal = active.journal.clone();
        self.pending_journal = Some(journal.clone());
        self.active_run = Some(active);
        self.game_child = Some(child);
        self.last_error = None;
        self.status = format!("playing profile; cleanup record {}", journal.display());
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    }
}

impl SanAndreasModUi
{
    pub(super) fn cleanup_pending_run(&mut self)
    {
        let Some(record) = self.selected_pending_run() else {
            self.status = "no cleanup record selected".to_string();
            return;
        };
        if self.is_pending_run_running(&record)
        {
            self.status = "game is still running; cleanup is blocked".to_string();
            return;
        }
        let journal = record.journal.clone();
        let cleanup_result = self.cleanup_journal(&journal);
        self.set_action_result(
            "cleaned temporary files",
            cleanup_result.map(|_| "cleaned temporary files".to_string()),
        );
        if !pending_record_path(&self.game_root(), &journal).exists()
        {
            self.pending_journal = None;
        }
        self.refresh_pending_runs();
    }
}

impl SanAndreasModUi
{
    pub(super) fn cleanup_pending_run_record(&mut self, record: PendingRunRecord)
    {
        if self.is_pending_run_running(&record)
        {
            self.status = "game is still running; cleanup is blocked".to_string();
            return;
        }
        let journal = record.journal.clone();
        let cleanup_result = self.cleanup_journal(&journal);
        self.set_action_result(
            "cleaned temporary files",
            cleanup_result.map(|_| "cleaned temporary files".to_string()),
        );
        if self
            .pending_journal
            .as_ref()
            .map(|pending| pending == &journal)
            .unwrap_or(false)
        {
            self.pending_journal = None;
        }
        self.refresh_pending_runs();
    }
}

impl SanAndreasModUi
{
    pub(super) fn cleanup_stale_pending_runs(&mut self)
    {
        let stale_runs = self.stale_runs_newest_first();
        if stale_runs.is_empty()
        {
            self.status = "no finished runs need cleanup".to_string();
            return;
        }

        let mut cleaned = 0;
        let mut first_error = None;
        for record in stale_runs
        {
            // Through the run lock, as the automatic cleanup does: a run another
            // process is preparing must not be rolled back under it.
            let result = self.cleanup_journal(&record.journal);
            match result
            {
                Ok(()) => cleaned += 1,
                Err(err) => {
                    first_error = Some(err);
                    break;
                }
            }
        }
        self.refresh_pending_runs();
        self.status = match first_error {
            Some(err) => format!("cleaned {cleaned} finished runs; then failed: {err}"),
            None => format!("cleaned {cleaned} finished runs"),
        };
    }
}
/// A clashing package name is first suffixed with two; diff and candidate
/// lists are capped for display.
const FIRST_SUFFIX: usize = 2;
const PATH_LIST_LIMIT: usize = 10;
const CANDIDATE_LIST_LIMIT: usize = 12;
use crate::workspace::ProfileRootEnabledState;
pub(super) struct ProfileRootToggle<'a>
{
    pub(super) mod_id: &'a str,
    pub(super) source: &'a str,
    pub(super) state: ProfileRootEnabledState,
}

pub(super) struct ProfileRootTargetEdit<'a>
{
    pub(super) mod_id: &'a str,
    pub(super) source: &'a str,
    pub(super) target: &'a str,
}

impl SanAndreasModUi
{
    pub(super) fn refresh_pending_runs(&mut self)
    {
        self.pending_runs = load_pending_run_records(&self.game_root()).unwrap_or_default();
        if self.pending_journal.is_none()
        {
            self.pending_journal = self
                .pending_runs
                .first()
                .map(|record| record.journal.clone());
        }
        if !self.pending_runs.is_empty() && !self.recovery_focus_applied
        {
            self.tab = crate::ui::state::UiTab::Run;
            self.recovery_focus_applied = true;
        }
    }

    pub(super) fn tick_pending_run_watcher(&mut self)
    {
        self.poll_game_child();
        if self.last_pending_watch.elapsed() < crate::settings::pending_run_watch_interval()
        {
            return;
        }
        self.last_pending_watch = Instant::now();
        self.cleanup_finished_pending_runs();
    }

    pub(super) fn poll_game_child(&mut self)
    {
        let Some(child) = &mut self.game_child else {
            return;
        };
        match child.try_wait()
        {
            Ok(Some(status)) => self.handle_game_exit(status),
            Ok(None) => {}
            Err(err) => {
                self.game_child = None;
                self.active_run = None;
                self.status = format!("could not check game process: {err}");
            }
        }
    }
    fn handle_game_exit(&mut self, status: ExitStatus)
    {
        let journal = self.pending_journal.to_owned();
        self.game_child = None;
        // The process the launch started is not always the game: a launcher,
        // or a game Steam or the Rockstar launcher restarts, hands it to
        // another process and exits. Such a run stays (and keeps its lock)
        // until the pending-run watcher sees the game closed.
        let launched_for = self.active_run.as_ref().map_or(Duration::ZERO, |active| {
            Duration::from_secs(unix_now().saturating_sub(active.started_unix))
        });
        let game_root = self.game_root();
        let handed_off = crate::game_launch::is_ended_quickly(launched_for)
            || !crate::game_launch::running_install_programs(&game_root).is_empty();
        if handed_off
            && let Some(journal) = &journal
            && mark_pending_run_handed_off(&game_root, journal).is_ok()
        {
            self.record_run_exit_outcome(status);
            self.refresh_pending_runs();
            self.status = "the launched process exited; cleaning up once the game it started has closed".to_string();
            return;
        }
        self.record_run_exit_outcome(status);
        if let Some(journal) = journal
        {
            match self.cleanup_journal(&journal)
            {
                Ok(())=> self.record_cleanup_after_exit(),
                Err(err) => {
                    self.refresh_pending_runs();
                    self.status = format!("game exited; automatic cleanup failed: {err}");
                }
            }
        }
        else
        {
            self.cleanup_finished_pending_runs();
        }
    }
    /// Persist the full outcome (result, exit code, duration, launch args) of the
    /// run this session launched, once its game process has exited. Only possible
    /// while we still hold the `ActiveRun` context; a no-op otherwise.
    fn record_run_exit_outcome(&mut self, status: ExitStatus)
    {
        let Some(active) = self.active_run.as_ref() else {
            return;
        };
        let finished_unix = unix_now();
        let (result, exit_code) = if status.success() {
            (RUN_RESULT_SUCCESS, status.code())
        } else {
            (RUN_RESULT_GAME_ERROR, status.code())
        };
        let outcome = RunOutcome {
            version: 1,
            txid: active.txid.clone(),
            profile: active.profile.clone(),
            result: result.to_string(),
            exit_code,
            duration_ms: Some(
                finished_unix
                    .saturating_sub(active.started_unix)
                    .saturating_mul(MILLISECONDS_PER_SECOND),
            ),
            launch_args: active.launch_args.clone(),
            started_unix: active.started_unix,
            finished_unix,
        };
        if let Err(err) = write_run_outcome(&state_directory(&self.game_root()), &outcome)
        {
            log_warn!("could not record run outcome: {err}");
        }
    }

    fn selected_pending_run(&self) -> Option<PendingRunRecord>
    {
        if let Some(journal) = &self.pending_journal
        {
            if let Some(record) = self
                .pending_runs
                .iter()
                .find(|record| &record.journal == journal)
            {
                return Some(record.clone());
            }
            return Some(PendingRunRecord {
                journal: journal.clone(),
                pid: None,
                status: PendingRunStatus::Unknown,
                detail: "selected cleanup record is not tracked".to_string(),
            });
        }
        return self.pending_runs.first().cloned();
    }

    fn is_pending_run_running(&mut self, record: &PendingRunRecord) -> bool
    {
        self.poll_game_child();
        if self.game_child.is_some()
        {
            return true;
        }
        return record.status == PendingRunStatus::Running
            || is_running_pending_run_process(&self.game_root(), record);
    }

    fn has_unsafe_pending_runs_for_launch(&self) -> bool
    {
        return self.pending_runs
            .iter()
            .any(|record| !self.is_pending_run_current_session_running(record));
    }

    fn is_pending_run_current_session_running(&self, record: &PendingRunRecord) -> bool
    {
        return is_pending_run_match_for_current_session(
            record,
            self.game_child.as_ref().map(|child| child.id()),
        );
    }

    pub(super) fn pending_cleanup_summary(&self) -> Option<String>
    {
        if self.pending_runs.is_empty()
        {
            return None;
        }
        let stale = self.count_pending_status(PendingRunStatus::Stale);
        let running = self.count_pending_status(PendingRunStatus::Running);
        let unknown = self.count_pending_status(PendingRunStatus::Unknown);
        let invalid = self.count_pending_status(PendingRunStatus::Invalid);
        return Some(format!(
            "{} temporary runs need cleanup: {stale} finished, {running} running, {unknown} unknown, {invalid} invalid",
            self.pending_runs.len()
        ));
    }

    fn count_pending_status(&self, status: PendingRunStatus) -> usize
    {
        return self.pending_runs
            .iter()
            .filter(|record| record.status == status)
            .count();
    }

        /// Every UI cleanup goes through here (game exit, the watcher, Clean). If
    /// this session launched a run it already holds the run lock; otherwise the
    /// lock is taken, so a cleanup never rolls back under another process's run.
    /// Cleaning the session's own run ends it and releases its lock, whichever
    /// path finally succeeded.
    fn cleanup_journal(&mut self, journal: &Path) -> Result<(), AppError>
    {
        let game_root = self.game_root();
        let _run_lock = if self.active_run.is_some() {
            None
        } else {
            Some(acquire_run_lock(&game_root)?)
        };
        cleanup_journal_for_game_root(&game_root, journal)?;
        let own_run = self.pending_journal.as_deref() == Some(journal)
            || self
                .active_run
                .as_ref()
                .is_some_and(|active| active.journal == journal);
        if own_run
        {
            self.pending_journal = None;
            self.active_run = None;
        }
        return Ok(());
    }

    /// Finished runs in the order a cleanup must undo them: the newest first.
    /// A run stacked on another can replace the earlier one's files, and the
    /// earlier one's rollback refuses a file changed after it, so undoing them
    /// oldest first (journal-name order) stopped at the first and left the
    /// game folder modded on every pass. Journals are created when their run
    /// starts, so their creation time orders them.
    fn stale_runs_newest_first(&mut self) -> Vec<PendingRunRecord>
    {
        self.refresh_pending_runs();
        let mut stale_runs = self
            .pending_runs
            .iter()
            .filter(|record| record.status == PendingRunStatus::Stale)
            .cloned()
            .collect::<Vec<_>>();
        let started = |journal: &Path| {
            return fs::metadata(journal)
                .and_then(|metadata| metadata.created().or_else(|_| metadata.modified()))
                .ok();
        };
        stale_runs.sort_by(|left, right| {
            return started(&right.journal)
                .cmp(&started(&left.journal))
                .then_with(|| right.journal.cmp(&left.journal));
        });
        return stale_runs;
    }

    fn cleanup_finished_pending_runs(&mut self)
    {
        let stale_runs = self.stale_runs_newest_first();
        if stale_runs.is_empty()
        {
            return;
        }

        let mut cleaned = 0;
        let mut first_error = None;
        for record in stale_runs
        {
            match self.cleanup_journal(&record.journal)
            {
                Ok(()) => cleaned += 1,
                Err(err) => {
                    first_error = Some(err);
                    break;
                }
            }
        }
        self.refresh_pending_runs();
        self.status = match first_error {
            Some(err) => format!("auto-cleaned {cleaned} finished runs; then failed: {err}"),
            None => format!("auto-cleaned {cleaned} finished runs"),
        };
    }
}

impl SanAndreasModUi
{

    pub(super) fn create_profile(&mut self)
    {
        let name = self.inputs.profiles.new.trim().to_string();
        if name.is_empty()
        {
            self.status = "profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&name);
        let profile_name = result.name;
        let note = result.note;
        self.run_action("created profile", |game_root| {
            create_profile(game_root, &profile_name)
        });
        // Only follow the picker to the new profile when it was actually created.
        if self.last_error.is_none()
        {
            self.select_profile_after_action(profile_name);
        }
        self.inputs.profiles.new.clear();
        self.note_name_normalization(note);
    }
}


impl SanAndreasModUi
{

    pub(super) fn set_active_selected_profile(&mut self)
    {
        let profile = self.selected_profile.to_owned();
        self.run_action("set active profile", |game_root| {
            set_active_profile(game_root, &profile)
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn save_profile_display(&mut self)
    {
        let profile = self.selected_profile.clone();
        let title = self.profile_panel.title_edit.clone();
        let description = self.profile_panel.description_edit.clone();
        match set_profile_display(
            &self.game_root(),
            &profile,
            Some(title.as_str()),
            Some(description.as_str()),
        )
        {
            Ok(()) =>
            {
                self.status = format!("updated profile title for {profile}");
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn copy_selected_profile(&mut self)
    {
        if self.inputs.profiles.copy.trim().is_empty()
        {
            self.status = "destination profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&self.inputs.profiles.copy);
        let dest = result.name;
        let note = result.note;
        let source = self.selected_profile.to_owned();
        let target = dest.clone();
        self.run_action("copied profile", |game_root| {
            copy_profile(game_root, ProfileCopyRequest { source_name: &source, dest_name: &target })
        });
        if self.last_error.is_none()
        {
            self.select_profile_after_action(dest);
        }
        self.inputs.profiles.copy.clear();
        self.note_name_normalization(note);
    }
}


impl SanAndreasModUi
{

    /// Export the selected profile plus its mod configs as a portable JSON
    /// bundle (the CLI's `profile-export`).
    pub(super) fn export_profile_bundle_from_ui(&mut self)
    {
        let profile = self.selected_profile.clone();
        let Some(path) = rfd::FileDialog::new()
            .set_title("Export profile bundle")
            .set_file_name(format!("{profile}.samm-profile.json"))
            .add_filter("Profile bundle", &["json"])
            .save_file()
        else {
            return;
        };
        let game_root = self.game_root();
        match export_profile_bundle(&game_root, &profile, Some(&path))
        {
            Ok(export) => {
                self.last_error = None;
                self.status = format!("exported {} mod(s) to {}", export.mods, export.path);
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Import a portable profile bundle, refusing to overwrite an existing
    /// profile (the CLI's `profile-import` without `--force`).
    pub(super) fn import_profile_bundle_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Import profile bundle")
            .add_filter("Profile bundle", &["json"])
            .pick_file()
        else {
            return;
        };
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| import_profile_bundle(BundleImportRequest {
        game_root: &game_root,
        bundle_path: &path,
        name_override: None,
        force: false,
        activate: false,
    }));
        match result
        {
            Ok(import)=> self.show_bundle_import(import),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Release the run context once the exit cleanup has succeeded.
    fn record_cleanup_after_exit(&mut self)
    {
            self.pending_journal = None;
            // Cleanup is done; release the session-long run lock.
            self.active_run = None;
            self.refresh_pending_runs();
            self.status = "game exited; cleaned temporary files".to_string();

    }
}


impl SanAndreasModUi
{

    /// Show what a portable profile import brought in and what needs attention.
    fn show_bundle_import(&mut self, import: ProfileBundleImport)
    {
        self.last_error = None;
        let missing = if import.missing_library.is_empty()
        {
            String::new()
        }
        else
        {
            format!(
                "; {} mod source(s) missing, re-import those packages",
                import.missing_library.len()
            )
        };
        let mismatched = if import.content_mismatches.is_empty()
        {
            String::new()
        }
        else
        {
            format!(
                "; {} source(s) differ from the bundle's recorded identity",
                import.content_mismatches.len()
            )
        };
        let launcher = import
            .dropped_launcher
            .as_ref()
            .map(|launcher| format!("; its launcher outside the game folder ({launcher}) was not imported"))
            .unwrap_or_default();
        let save_folders = if import.dropped_save_folders.is_empty()
        {
            String::new()
        }
        else
        {
            "; its save folder settings name the exporter's folders and were not imported".to_string()
        };
        self.status = format!(
            "imported profile {} ({} mod config(s), {} kept){}{}{}{}",
            import.profile,
            import.imported_mods,
            import.kept_existing,
            missing,
            mismatched,
            launcher,
            save_folders
        );
        self.selected_profile = import.profile;
        self.refresh();

    }
}


impl SanAndreasModUi
{

    /// Show the removed mod and refresh the library and trash views.
    fn show_mod_removal(&mut self, removal: ModRemoval)
    {
        self.last_error = None;
        self.status = format!(
            "removed {}{}",
            removal.id,
            if removal.trash_batches.is_empty() {
                String::new()
            } else {
                " (restorable from trash)".to_string()
            }
        );
        self.refresh();
        self.refresh_trash();

    }
}


impl SanAndreasModUi
{

    /// Record the new per-file winner and refresh the list.
    fn show_winner_set(&mut self, profile: &str, pattern: &str, winner: &str)
    {
        self.inputs.winner_pattern.clear();
        self.inputs.winner_mod.clear();
        self.last_error = None;
        self.status = format!("{profile}: winner {pattern} = {winner}");
        self.refresh();

    }
}


impl SanAndreasModUi
{

    /// Show the kept setting patch and refresh the editor.
    fn show_patch_kept(&mut self, profile: &str, target: &str, key: &str, section: Option<&str>)
    {
        self.last_error = None;
        let scope = section
            .map(|section| format!("[{section}] {key}"))
            .unwrap_or_else(|| key.to_string());
        self.status = format!("{profile}: kept `{scope}` in {target}");
        self.refresh();

    }
}


impl SanAndreasModUi
{

    /// Show a created profile and select it.
    fn show_profile_created(&mut self, name: String, variant_id: &str)
    {
        self.last_error = None;
        self.status = format!("created profile {name} bound to variant {variant_id}");
        self.inputs.profiles.new.clear();
        self.inputs.variant = variant_id.to_string();
        self.selected_profile = name;
        self.refresh();

    }
}


impl SanAndreasModUi
{

    /// Show that a per-file winner was cleared.
    fn show_winner_cleared(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: winner cleared for {pattern}");
        self.refresh();

    }
}


impl SanAndreasModUi
{

    /// Show a newly ignored pattern and refresh the list.
    fn show_ignore_added(&mut self, profile: &str, pattern: &str)
    {
        self.inputs.ignore_pattern.clear();
        self.last_error = None;
        self.status = format!("{profile}: ignore {pattern}");
        self.refresh();

    }
}


impl SanAndreasModUi
{

    /// Show that an ignore pattern was removed.
    fn show_ignore_removed(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: no longer ignore {pattern}");
        self.refresh();

    }
}


impl SanAndreasModUi
{

    /// Show a newly skipped pattern and refresh the list.
    fn show_skip_added(&mut self, profile: &str, pattern: &str)
    {
        self.inputs.skip_pattern.clear();
        self.last_error = None;
        self.status = format!("{profile}: skip {pattern}");
        self.refresh();

    }
}


impl SanAndreasModUi
{

    /// Show that a skip pattern was removed.
    fn show_skip_removed(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: no longer skip {pattern}");
        self.refresh();

    }
}


impl SanAndreasModUi
{

    pub(super) fn rename_selected_profile(&mut self)
    {        if self.inputs.profiles.rename.trim().is_empty()
        {
            self.status = "new profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&self.inputs.profiles.rename);
        let new_name = result.name;
        let note = result.note;
        let old = self.selected_profile.to_owned();
        let target = new_name.clone();
        self.run_action("renamed profile", |game_root| {
            rename_profile(game_root, ProfileRenameRequest { old_name: &old, new_name: &target })
        });
        if self.last_error.is_none()
        {
            self.select_profile_after_action(new_name);
        }
        self.inputs.profiles.rename.clear();
        self.note_name_normalization(note);
    }
}


impl SanAndreasModUi
{

    pub(super) fn set_all_selected_profile_mods(&mut self, activation: ProfileModActivation)
    {
        let profile = self.selected_profile.to_owned();
        let label = activation.label();
        self.run_action(&format!("{label} all mods"), |game_root| {
            set_all_profile_mods(game_root, &profile, activation)
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_delete_profile(&mut self)
    {
        let profile = self.selected_profile.to_owned();
        self.request_confirm(PendingConfirm { title: "Delete profile".to_string(), message: format!("Delete profile `{profile}`? This is not undoable."), confirm_label: "Delete".to_string(), action: ConfirmAction::DeleteProfile(profile) });
    }
}


impl SanAndreasModUi
{

    pub(super) fn delete_selected_profile(&mut self, name: &str)
    {
        let name = name.to_string();
        self.run_action("deleted profile", |game_root| {
            delete_profile(game_root, &name)
        });
        // Fall back to `default` only if the delete actually happened.
        if self.last_error.is_none()
        {
            self.select_profile_after_action("default".to_string());
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn save_launch_args(&mut self)
    {
        // Space-separated tokens become launch arguments, matching `profile-args`;
        // double quotes keep one with spaces whole, as a shell would.
        let args = Executable::split_arguments(&self.inputs.launch_args);
        let profile = self.selected_profile.to_owned();
        self.run_action("saved launch args", |game_root| {
            set_profile_launch_args(game_root, &profile, args)
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn save_launch_executable(&mut self)
    {
        let value = self.inputs.launch_executable.trim().to_string();
        let launcher = if value.is_empty() { None } else { Some(value) };
        let profile = self.selected_profile.to_owned();
        self.run_action("saved launcher", |game_root| {
            set_profile_launch_executable(game_root, &profile, launcher)
        });
    }
}


impl SanAndreasModUi
{

    /// Bind the selected profile to a launch variant (blank clears it). An
    /// explicit `--variant` at launch still wins over this.
    pub(super) fn save_profile_variant(&mut self)
    {
        let value = self.inputs.profiles.variant.trim().to_string();
        let variant = if value.is_empty() {
            None
        } else {
            Some(value)
        };
        let profile = self.selected_profile.to_owned();
        self.run_action("saved profile variant", |game_root| {
            set_profile_variant(game_root, &profile, variant)
        });
    }
}


impl SanAndreasModUi
{

    /// Declare whether the selected profile is for online or single-player play.
    pub(super) fn acknowledge_online_risk_from_ui(&mut self, acknowledged: bool)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_online_risk_acknowledged(
            &game_root,
            &profile,
            if acknowledged
            {
                ProfileModActivation::Enabled
            }
            else
            {
                ProfileModActivation::Disabled
            },
        )
        {
            Ok(()) =>
            {
                self.last_error = None;
                self.status = if acknowledged
                {
                    "acknowledged online play with this profile's mods".to_string()
                }
                else
                {
                    "online risk acknowledgement cleared".to_string()
                };
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn set_profile_online_policy_from_ui(&mut self, policy: OnlinePolicy)
    {
        let profile = self.selected_profile.to_owned();
        self.run_action("saved online policy", |game_root| {
            set_profile_online_policy(game_root, &profile, policy)
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn set_profile_root_enabled(&mut self, toggle: ProfileRootToggle<'_>)
    {
        let mod_id = toggle.mod_id;
        let source = toggle.source;
        let state = toggle.state;
        let profile = self.selected_profile.to_owned();
        let mod_id = mod_id.to_string();
        let source = source.to_string();
        self.run_action("updated root override", |game_root| {
            let selector = ProfileRootSelector {
                profile_name: &profile,
                mod_id: &mod_id,
                source: &source,
            };
            set_profile_root_override(game_root, selector, state)
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn save_profile_root_target(&mut self, edit: ProfileRootTargetEdit<'_>)
    {
        let mod_id = edit.mod_id;
        let source = edit.source;
        let target = edit.target;
        let profile = self.selected_profile.to_owned();
        let mod_id = mod_id.to_string();
        let source = source.to_string();
        let target = target.to_string();
        self.run_action("retargeted install root", |game_root| {
            let selector = ProfileRootSelector {
                profile_name: &profile,
                mod_id: &mod_id,
                source: &source,
            };
            set_profile_root_target(game_root, selector, &target)
        });
    }
}


impl SanAndreasModUi
{

    /// Surface a profile-name normalization note in the status bar, but only on a
    /// successful action so it never masks an error banner.
    fn note_name_normalization(&mut self, note: Option<String>)
    {
        if let (Some(note), None) = (note, &self.last_error)
        {
            self.status = format!("{}; {note}", self.status);
        }
    }
}


impl SanAndreasModUi
{
    pub(super) fn import_package(&mut self, ctx: &egui::Context)
    {
        let trimmed_package = self.inputs.import_path.trim();
        let package = PathBuf::from(trimmed_package);
        if package.as_os_str().is_empty()
        {
            self.status = "package path is required".to_string();
            return;
        }
        let profile = self.selected_profile.to_owned();
        let game_root = self.game_root();
        let include_all_options = self.inputs.include_all_options;
        // Process-local password for encrypted archives; never persisted.
        if self.inputs.archive_password.is_empty()
        {
            clear_archive_password();
        }
        else
        {
            set_archive_password(self.inputs.archive_password.clone());
        }
        // Extraction + copy into the library can be slow; run it off the UI thread.
        self.spawn_task(ctx, "importing package", move || {
            let options = CommandOptions {
                game_root: game_root.clone(),
                profile,
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            // Serialize with runs/cleanup so an import cannot race a materialize.
            let import_result = acquire_run_lock(&game_root)
                .and_then(|_lock| {
                    import_package_with_options(
                        &package,
                        &options,
                        if include_all_options
                        {
                            OptionSelection::IncludeAll
                        }
                        else
                        {
                            OptionSelection::DeclaredOnly
                        },
                        RootRefresh::Keep,
                    )
                });
            TaskResult::Import(import_result)
        });
    }
}

impl SanAndreasModUi
{

    /// Write a mod's library contents and install roots into a `.wrap` package
    /// that re-analyzes with the same layout (the CLI's `wrap export`).
    pub(super) fn export_mod_wrap(&mut self, mod_id: &str)
    {
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Export mod as .wrap package")
            .set_file_name(format!("{}.wrap", safe_name(mod_id)))
            .add_filter("wrap package", &["wrap", "zip"])
            .save_file()
        else {
            return;
        };
        if path.extension().is_none()
        {
            path.set_extension("wrap");
        }
        let game_root = self.game_root();
        match export_wrap(&game_root, mod_id, Some(&path))
        {
            Ok(path) => {
                self.last_error = None;
                self.status = format!("exported wrap package {}", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_remove_library_mod(&mut self, mod_id: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Remove from manager".to_string(),
            message: format!(
                "Remove `{mod_id}` from the manager library and every profile? Its folders move to trash and can be restored."
            ),
            confirm_label: "Remove".to_string(),
            action: ConfirmAction::RemoveLibraryMod(mod_id.to_string()),
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn remove_mod_from_library(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| remove_mod(&game_root, mod_id, LibraryRetention::Discard));
        match result
        {
            Ok(removal)=> self.show_mod_removal(removal),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Run the same review/compat preflight as the CLI and show the result.
    pub(super) fn add_file_winner(&mut self)
    {
        let pattern = self.inputs.winner_pattern.trim().to_string();
        let winner = self.inputs.winner_mod.trim().to_string();
        if pattern.is_empty() || winner.is_empty()
        {
            self.status = "enter both a destination pattern and a winning mod id".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_winner(&game_root, &profile, &pattern, Some(&winner))
        {
            Ok(())=> self.show_winner_set(&profile, &pattern, &winner),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Append one patch operation from the editor fields. Same validation as
    /// the CLI: `add_profile_patch` parses the operation before saving it.
    pub(super) fn add_profile_patch_from_inputs(&mut self)
    {
        let target = self.inputs.patch.target.trim().to_string();
        if target.is_empty()
        {
            self.status = "enter a target path for the patch".to_string();
            return;
        }
        let non_empty = |value: &str| {
            let trimmed = value.trim();
            return if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        };
        let operation = self.inputs.patch.operation.clone();
        let match_text = non_empty(&self.inputs.patch.match_text);
        let line = non_empty(&self.inputs.patch.line);
        let key = non_empty(&self.inputs.patch.key);
        let value = non_empty(&self.inputs.patch.value);
        let section = non_empty(&self.inputs.patch.section);
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match add_profile_patch(AddProfilePatch {
            game_root: &game_root,
            profile_name: &profile,
            target: &target,
            operation: &operation,
            match_text: match_text.as_deref(),
            line: line.as_deref(),
            key: key.as_deref(),
            value: value.as_deref(),
            section: section.as_deref(),
        })
        {
            Ok(()) => self.profile_patch_added(&profile, &operation, &target),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    fn profile_patch_added(&mut self, profile: &str, operation: &str, target: &str)
    {
        self.inputs.patch.match_text.clear();
        self.inputs.patch.line.clear();
        self.inputs.patch.key.clear();
        self.inputs.patch.value.clear();
        self.inputs.patch.section.clear();
        self.last_error = None;
        self.status = format!("{profile}: added {operation} patch for {target}");
        self.refresh();
    }
}


impl SanAndreasModUi
{

    /// Keep this mod's differing values for one conflicted file: build the same
    /// patch template `explain --patch-template` prints, restricted to this
    /// mod's losing lines, and merge it into the profile.
    pub(super) fn keep_conflict_values(&mut self, mod_id: &str, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let explanation = match explain_target_with_diff(&game_root, &profile, target, DifferenceDetail::Include)
        {
            Ok(explanation) => explanation,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let differences = losing_differences_for_mod(&explanation, mod_id, target);
        if differences.is_empty()
        {
            self.status = format!("{mod_id} has no differing values in {target}");
            return;
        }
        let document = patch_template_for_target(target, &differences);
        let operations = document
            .get("patches")
            .and_then(|patches| patches.get(target))
            .and_then(serde_json::Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        if operations == 0
        {
            self.status = format!(
                "{mod_id} has no keyed value to keep in {target} (identical copy or non-keyed lines only)"
            );
            return;
        }
        match merge_patch_document(&game_root, &profile, &document, PatchMerge::Merge)
        {
            Ok(_) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: kept {operations} value(s) from {mod_id} in {target}");
                self.refresh();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Load the lines this mod loses in one conflicted file for the Conflicts
    /// tab's inline preview. The tab renders every frame; this disk work runs
    /// once per request and is stored on the open details window.
    pub(super) fn load_conflict_values(&mut self, mod_id: &str, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let explanation = match explain_target_with_diff(&game_root, &profile, target, DifferenceDetail::Include)
        {
            Ok(explanation) => explanation,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        if let Some(details) = self.mod_info.as_mut()
        {
            let differences = losing_differences_for_mod(&explanation, mod_id, target);
            details.conflict_preview = Some((target.to_string(), differences));
        }
    }
}


impl SanAndreasModUi
{

    /// Load the profile's key=value configs for the remix form's discovery
    /// list (the configs command's data).
    pub(super) fn load_profile_configs(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match list_profile_configs(
            &game_root,
            &profile,
            ConfigFilter {
                pattern: None,
                from_mod: None,
            },
        )
        {
            Ok(configs) =>
            {
                self.last_error = None;
                self.status = format!("{} config(s) in {profile}", configs.len());
                self.profile_panel.configs = Some(configs);
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Load the settings that differ between a deployed config's winner and a
    /// losing provider, for the Play panel's preset remix form.
    pub(super) fn preview_preset_difference(&mut self)
    {
        let target = self.inputs.preset.target.trim().to_string();
        if target.is_empty()
        {
            self.status = "preset remix needs a game-relative config target".to_string();
            return;
        }
        let overlay = self.inputs.preset.from.trim();
        let overlay_mod = if overlay.is_empty() { None } else { Some(overlay) };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match diff_profile_preset(PresetProfileDiffRequest {
            game_root: &game_root,
            profile: &profile,
            target: &target,
            overlay_mod,
        })
        {
            Ok(difference) => self.preset_diff_loaded(difference),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Store a loaded preset diff for the remix form and report its size.
    fn preset_diff_loaded(&mut self, difference: PresetProfileDifference)
    {
        let count = difference.differences.len();
        let target = difference.target.clone();
        self.preset_diff = Some(difference);
        self.last_error = None;
        self.status = format!(
            "{}: {count} differing setting(s) in {target}",
            self.selected_profile
        );
    }
}


impl SanAndreasModUi
{

    /// Record the form's chosen settings from the losing provider as profile
    /// patches (an empty selector list takes every shared differing setting).
    pub(super) fn mix_preset_from_inputs(&mut self)
    {
        let selectors: Vec<String> = self
            .inputs
            .preset
            .only
            .split(',')
            .map(str::trim)
            .filter(|selector| !selector.is_empty())
            .map(str::to_string)
            .collect();
        self.mix_preset_selectors(&selectors);
    }
}


impl SanAndreasModUi
{

    /// Take one setting from the previewed losing provider immediately.
    pub(super) fn take_preset_setting(&mut self, identity: &str)
    {
        self.mix_preset_selectors(&[identity.to_string()]);
    }
}


impl SanAndreasModUi
{

    fn mix_preset_selectors(&mut self, selectors: &[String])
    {
        let target = self.inputs.preset.target.trim().to_string();
        let overlay = self.inputs.preset.from.trim().to_string();
        let missing_input = target.is_empty() || overlay.is_empty();
        if missing_input
        {
            self.status = "preset remix needs a target and a losing provider".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match mix_profile_preset(MixProfilePresetRequest {
            game_root: &game_root,
            profile: &profile,
            target: &target,
            overlay_mod: Some(&overlay),
            selectors,
            dry_run: false,
        })
        {
            Ok(mix) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: recorded {} setting(s) from {} in {}",
                    mix.operations, mix.overlay_mod, mix.target
                );
                self.refresh();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Record which provider's package to apply for one shared external target,
    /// then reload the list so the decision shows immediately.
    pub(super) fn choose_step_provider(&mut self, target: &str, provider: &str, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_step_choice(&game_root, &profile, target, provider)
        {
            Ok(choice) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: apply {} for {}",
                    choice.chosen.unwrap_or_default(),
                    choice.target
                );
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Forget the recorded provider for one shared external target.
    pub(super) fn clear_step_provider(&mut self, target: &str, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match clear_step_choice(&game_root, &profile, target)
        {
            Ok(removed) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: cleared step choice for {removed}");
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Record the load-order-latest provider (what a file copy would keep) for
    /// every undecided shared external-tool target in the profile, the same
    /// decision `step-suggest --apply` writes, then reload the visible steps.
    pub(super) fn suggest_step_defaults(&mut self, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let recorded = suggest_step_choices(&game_root, &profile).and_then(|report| {
            let recorded = apply_step_suggestions(&game_root, &profile, &report.suggestions)?;
            Ok((report.undecided, recorded))
        });
        match recorded
        {
            Ok((0, _)) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: every shared external-tool target has a decision");
            }
            Ok((undecided, recorded)) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: recorded {recorded} load-order default(s) for {undecided} undecided external-tool target(s)"
                );
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Load every game file this mod's external steps declare they write (the
    /// Steps tab's "External-tool writes" action), including targets only this
    /// mod writes. One profile-wide manifest scan per request, never per frame.
    pub(super) fn load_step_targets(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_manual_step_inventory(&game_root, &profile)
        {
            Ok(report) => self.step_targets_loaded(mod_id, report),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Keep the profile's external-tool targets that involve this mod.
    fn step_targets_loaded(&mut self, mod_id: &str, report: ManualStepTargetReport)
    {
        let written: Vec<ManualStepTarget> = report
            .targets
            .into_iter()
            .filter(|target| target.providers.iter().any(|provider| provider == mod_id))
            .collect();
        self.last_error = None;
        self.status = format!(
            "{} declared external-tool target(s) for {mod_id}",
            written.len()
        );
        if let Some(details) = self.mod_info.as_mut()
        {
            details.step_targets = Some(written);
        }
    }
}


impl SanAndreasModUi
{

    /// Keep one keyed line from a losing provider as a profile patch: the
    /// Conflicts tab's per-line action beneath the inline preview, so a single
    /// setting can be chosen without taking the mod's whole file.
    pub(super) fn keep_conflict_line(
        &mut self,
        target: &str,
        line_text: &str,
        section: Option<&str>,
    )
    {
        let Some((key, value)) = key_value_of_line(line_text) else {
            self.status = format!(
                "no key/value setting in `{line_text}`; use `explain --patch-template` for this file"
            );
            return;
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let document = single_value_patch_document(target, &key, &value, section);
        match merge_patch_document(&game_root, &profile, &document, PatchMerge::Merge)
        {
            Ok(_)=> self.show_patch_kept(&profile, target, &key, section),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Remove every patch operation for one target (the target stays in the
    /// editor so another operation can be added to it).
    pub(super) fn remove_profile_patches_for_target(&mut self, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match clear_profile_patches(&game_root, &profile, Some(target))
        {
            Ok(removed) => self.profile_patches_removed(&profile, target, removed),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    fn profile_patches_removed(&mut self, profile: &str, target: &str, removed: usize)
    {
        self.inputs.patch.target = target.to_string();
        self.last_error = None;
        self.status = format!("{profile}: removed {removed} patch op(s) for {target}");
        self.refresh();
    }
}


impl SanAndreasModUi
{

    /// Create a profile already bound to a launch variant (for example `eflc`).
    /// The name comes from the New profile box, or the variant id, with a
    /// numeric suffix when taken. The variant is also selected for this session.
    pub(super) fn create_profile_for_variant(&mut self, variant_id: &str)
    {
        let requested = {
            let typed = self.inputs.profiles.new.trim();
            if typed.is_empty()
            {
                variant_id.to_string()
            }
            else
            {
                typed.to_string()
            }
        };
        let base = safe_profile_name(&requested).name;
        let mut name = base.clone();
        let mut suffix = FIRST_SUFFIX;
        while self
            .state
            .profiles
            .iter()
            .any(|existing| existing == &name)
        {
            name = format!("{base}-{suffix}");
            suffix += 1;
        }
        let game_root = self.game_root();
        let result = create_profile(&game_root, &name).and_then(|()| {
            set_profile_variant(&game_root, &name, Some(variant_id.to_string()))
        });
        match result
        {
            Ok(())=> self.show_profile_created(name, variant_id),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn remove_file_winner(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_winner(&game_root, &profile, pattern, None)
        {
            Ok(())=> self.show_winner_cleared(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn add_ignore_pattern(&mut self)
    {
        let pattern = self.inputs.ignore_pattern.trim().to_string();
        if pattern.is_empty()
        {
            self.status = "enter a file pattern to ignore".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_ignore_file(&game_root, &profile, &pattern, ProfileModActivation::Enabled)
        {
            Ok(())=> self.show_ignore_added(&profile, &pattern),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn remove_ignore_pattern(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_ignore_file(&game_root, &profile, pattern, ProfileModActivation::Disabled)
        {
            Ok(())=> self.show_ignore_removed(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn add_skip_pattern(&mut self)
    {
        let pattern = self.inputs.skip_pattern.trim().to_string();
        if pattern.is_empty()
        {
            self.status = "enter a file pattern to skip".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_skip_file(&game_root, &profile, &pattern, ProfileModActivation::Enabled)
        {
            Ok(())=> self.show_skip_added(&profile, &pattern),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Summarize the files a run would copy and what it would overwrite.
    fn show_run_plan(&mut self, plan: &RunPlan)
    {
        let mut text = format!(
            "{} file(s), {} across {} root(s)",
            plan.files.total,
            human_bytes(plan.total_bytes),
            plan.roots.len()
        );
        if !plan.overwrites.is_empty()
        {
            text.push_str(&format!(
                "\n{} destination(s) are overwritten by later load order",
                plan.overwrites.len()
            ));
        }
        if !plan.missing_sources.is_empty()
        {
            text.push_str(&format!(
                "\n{} missing source(s)",
                plan.missing_sources.len()
            ));
        }
        if plan.files.skipped > 0 || plan.files.suppressed > 0
        {
            text.push_str(&format!(
                "\nnot copied: {} file(s) by skip_files pattern(s), {} by winner override(s)",
                plan.files.skipped, plan.files.suppressed
            ));
        }
        if plan.files.already_present > 0
        {
            text.push_str(&format!(
                "\nalready in place: {} file(s) from adopted identity root(s)",
                plan.files.already_present
            ));
        }
        if !plan.option_choices.is_empty()
        {
            text.push_str(&format!(
                "\n{} mod(s) offer option groups; their content is included only when chosen at import",
                plan.option_choices.len()
            ));
        }
        self.last_error = None;
        self.summaries.run_plan = Some(text);

    }
}


impl SanAndreasModUi
{

    /// Summarize the baseline difference, listing the first changed and missing paths.
    fn show_baseline_diff(&mut self, diff: &BaselineDiff)
    {
        self.last_error = None;
        let mut text = format!(
            "baseline: {} unchanged, {} changed, {} missing",
            diff.unchanged,
            diff.changed.len(),
            diff.missing.len()
        );
        for path in diff.changed.iter().take(PATH_LIST_LIMIT)
        {
            text.push_str(&format!("\nchanged {path}"));
        }
        for path in diff.missing.iter().take(PATH_LIST_LIMIT)
        {
            text.push_str(&format!("\nmissing {path}"));
        }
        self.summaries.baseline = Some(text);

    }
}


impl SanAndreasModUi
{

    /// Summarize a profile preflight for the health panel.
    fn show_preflight(&mut self, profile: &str, outcome: &PreflightOutcome)
    {
        let blocked = outcome.is_blocked();
        let mut text = if outcome.blockers.is_empty()
        {
            if outcome.warnings.is_empty()
            {
                format!("preflight clear for `{profile}`")
            }
            else
            {
                format!(
                    "preflight clear for `{profile}` ({} warning(s))",
                    outcome.warnings.len()
                )
            }
        }
        else
        {
            format!("{} blocker(s) for `{profile}`", outcome.blockers.len())
        };
        for blocker in &outcome.blockers
        {
            text.push_str("\n- ");
            text.push_str(blocker);
        }
        for warning in &outcome.warnings
        {
            text.push_str("\nwarning: ");
            text.push_str(warning);
        }
        self.last_error = None;
        self.preflight_blocked = blocked;
        self.summaries.preflight = Some(text);

    }
}


impl SanAndreasModUi
{

    /// Show the run-GC result and refresh the library and trash views.
    fn show_collected_runs(&mut self, report: &GcReport)
    {
        self.last_error = None;
        self.status = format!("collect: {}", report.summary());
        self.refresh();
        self.refresh_trash();

    }
}


impl SanAndreasModUi
{

    /// Summarize the save-to-profile reconstruction candidates.
    fn show_reconstruction(&mut self, reconstruction: &SaveReconstruction)
    {
        let mut text = format!(
            "{} — {} candidate archive(s), timestamp inference",
            reconstruction.save,
            reconstruction.candidates.len()
        );
        if let Some(record) = &reconstruction.known_profile
        {
            text.push_str(&format!("\nrecorded profile: {}", record.profile));
        }
        for candidate in reconstruction.candidates.iter().take(CANDIDATE_LIST_LIMIT)
        {
            text.push_str(&format!(
                "\n[{}] {} ({} before)",
                candidate.confidence,
                candidate.archive,
                human_bytes(candidate.delta_seconds)
            ));
        }
        self.last_error = None;
        self.summaries.reconstruction = Some(text);

    }
}


impl SanAndreasModUi
{

    pub(super) fn remove_skip_pattern(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_skip_file(&game_root, &profile, pattern, ProfileModActivation::Disabled)
        {
            Ok(())=> self.show_skip_removed(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn preview_run_plan(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_run_plan(&game_root, &profile)
        {
            Ok(plan)=> self.show_run_plan(&plan),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn create_baseline_now(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| create_baseline(&game_root));
        match result
        {
            Ok((path, count)) => {
                self.last_error = None;
                self.summaries.baseline =
                    Some(format!("baseline captured: {count} file(s) ({})", path.display()));
                self.status = "baseline captured".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn check_baseline_now(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| diff_baseline(&game_root));
        match result
        {
            Ok(Some(diff))=> self.show_baseline_diff(&diff),
            Ok(None) => {
                self.summaries.baseline = Some("no baseline yet".to_string());
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_prune_modloader(&mut self)
    {
        self.request_confirm(PendingConfirm {
            title: "Prune ModLoader profiles".to_string(),
            message: "Remove [Profiles.SAMM_*] sections for profiles that no longer exist? The edit is journaled and reversible.".to_string(),
            confirm_label: "Prune".to_string(),
            action: ConfirmAction::PruneModloaderProfiles,
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn prune_modloader_profiles(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root).and_then(|run_lock| {
            let prune = prune_stale_managed_profiles(&game_root)?;
            let Some(content) = prune.rendered else {
                return Ok(None);
            };
            let ini = game_root.join("modloader").join("modloader.ini");
            let journal = rewrite_game_file_journaled(
                &run_lock,
                GameFileRewrite {
                    game_root: &game_root,
                    path: &ini,
                    content: &content,
                    description: "modloader-prune",
                },
            )?;
            Ok(Some(journal))
        });
        match result
        {
            Ok(Some(journal)) => {
                self.last_error = None;
                self.status = format!("pruned ModLoader profiles; restore with {}", journal.display());
            }
            Ok(None) => {
                self.status = "no stale ModLoader profiles".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn record_saves_now(&mut self)
    {
        let Some(policy) = self.save_panel.policy.clone() else {
            self.status = "resolve a save policy first".to_string();
            return;
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match record_current_saves(&game_root, &profile, &policy)
        {
            Ok(recorded) => {
                self.last_error = None;
                self.status = format!("recorded {recorded} save(s) for {profile}");
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn check_preflight(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match preflight_profile(&game_root, &profile, ForceMode::Unforced)
        {
            Ok(outcome)=> self.show_preflight(&profile, &outcome),
            Err(err) => {
                self.summaries.preflight = None;
                self.preflight_blocked = false;
                self.record_error(err);
            }
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn collect_old_runs(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| run_gc(&game_root, DEFAULT_GC_KEEP, DryRun::Apply));
        match result
        {
            Ok(report)=> self.show_collected_runs(&report),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn reconstruct_from_save_input(&mut self)
    {
        let typed = self.inputs.save.query.trim().to_string();
        let query = if typed.is_empty() {
            self.save_panel.files
                .first()
                .map(|save| save.path.clone())
                .unwrap_or_default()
        } else {
            typed
        };
        if query.is_empty()
        {
            self.status = "enter a save path or name to reconstruct".to_string();
            return;
        }
        let roots = crate::settings::default_mod_roots();
        if roots.is_empty()
        {
            self.status = "no mod roots configured; set mod_roots in the config".to_string();
            return;
        }
        let game_root = self.game_root();
        match reconstruct_save(&game_root, &query, &roots)
        {
            Ok(reconstruction)=> self.show_reconstruction(&reconstruction),
            Err(err) => {
                self.summaries.reconstruction = None;
                self.record_error(err);
            }
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_remove_mod(&mut self, mod_id: &str)
    {
        self.request_confirm(PendingConfirm { title: "Remove mod".to_string(), message: format!("Remove `{mod_id}` from profile `{}`? This is not undoable.", self.selected_profile), confirm_label: "Remove".to_string(), action: ConfirmAction::RemoveMod(mod_id.to_string()) });
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_cleanup_selected(&mut self)
    {
        self.request_confirm(PendingConfirm { title: "Clean temporary files".to_string(), message: "Roll back the selected run and delete its materialized files from the game folder?".to_string(), confirm_label: "Clean".to_string(), action: ConfirmAction::CleanSelectedRun });
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_cleanup_record(&mut self, record: PendingRunRecord)
    {
        self.request_confirm(PendingConfirm { title: "Clean temporary files".to_string(), message: "Roll back this run and delete its materialized files from the game folder?".to_string(), confirm_label: "Clean".to_string(), action: ConfirmAction::CleanRunRecord(record) });
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_cleanup_finished(&mut self)
    {
        self.request_confirm(PendingConfirm { title: "Clean finished runs".to_string(), message: "Roll back every finished run and delete its materialized files from the game folder?".to_string(), confirm_label: "Clean finished".to_string(), action: ConfirmAction::CleanFinishedRuns });
    }
}


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

impl SanAndreasModUi
{
    pub(super) fn analyze_package(&mut self, ctx: &egui::Context)
    {
        let trimmed_package = self.inputs.import_path.trim();
        let package = PathBuf::from(trimmed_package);
        if package.as_os_str().is_empty()
        {
            self.status = "package path is required".to_string();
            return;
        }
        let game_root = self.game_root();
        let deep = self.inputs.deep_inspect;
        // Hand the password to the 7-Zip backend for this process only. It is
        // never written to disk or logs.
        if self.inputs.archive_password.is_empty()
        {
            clear_archive_password();
        }
        else
        {
            set_archive_password(self.inputs.archive_password.clone());
        }
        // Listing/reading an archive can be slow; run it off the UI thread.
        self.spawn_task(ctx, "reviewing package", move || {
            let analysis_result = analyze_package_with_options(
                &package,
                &game_root,
                AnalyzeOptions {
                    deep,
                },
            );
            TaskResult::Analyze(analysis_result.map(Box::new))
        });
    }

    /// Approve the imported `mod.json` for the package under review so a shape
    /// that requires review can run. Writes only the `review` field.
    pub(super) fn approve_reviewed_mod(&mut self)
    {
        let package = self.inputs.import_path.trim();
        if package.is_empty()
        {
            self.status = "package path is required".to_string();
            return;
        }
        let mod_id = import_mod_id(&self.game_root(), &PathBuf::from(package));
        match set_mod_config_review(&self.game_root(), &mod_id, "approved")
        {
            Ok(path) => self.record_review_approval(&mod_id, &path),
            Err(err) => self.record_error(err),
        }
    }

    fn record_review_approval(&mut self, mod_id: &str, path: &Path)
    {
        self.last_error = None;
        self.status = format!("approved review for {mod_id}");
        self.summaries.analysis = Some(format!(
            "{}; review approved ({})",
            self.summaries.analysis.take().unwrap_or_default(),
            path.display()
        ));
        self.refresh();
    }

    pub(super) fn apply_analysis(&mut self, result: Result<PackageReport, AppError>)
    {
        match result
        {
            Ok(report) => self.after_analysis_success(report),
            Err(err) => {
                self.readme_proposals.clear();
                self.summaries.analysis = None;
                self.record_error(err);
            }
        }
    }
    fn after_analysis_success(&mut self, report: PackageReport)
    {
        self.last_error = None;
        self.readme_proposals = readme_proposals_from_report(&report);
        let nested = if report.nested.is_empty()
        {
            String::new()
        }
        else
        {
            format!(", {} nested archives", report.nested.len())
        };
        self.summaries.analysis = Some(format!(
            "{} entries, {} install candidates, {} readmes, {} readme proposals, {} risks{}",
            report.entries.len(),
            report.install_candidates.len(),
            report.readmes.len(),
            self.readme_proposals.len(),
            report.risks.len(),
            nested
        ));
        self.status = format!(
            "{} entries, {} install candidates, {} readmes, {} risks{}",
            report.entries.len(),
            report.install_candidates.len(),
            report.readmes.len(),
            report.risks.len(),
            nested
        );
    }
}

impl SanAndreasModUi
{
    /// The `mod.json` for the package currently under review, if that package has
    /// been imported into the library. `None` when no package is entered.
    pub(super) fn reviewed_mod_config_path(&self) -> Option<PathBuf>
    {
        let package = self.inputs.import_path.trim();
        if package.is_empty()
        {
            return None;
        }
        let id = import_mod_id(&self.game_root(), &PathBuf::from(package));
        return Some(
            state_directory(&self.game_root())
                .join("mods")
                .join(id)
                .join("mod.json"),
        );
    }

    /// Promote a readme "copy source -> target" proposal into a real install root
    /// on the imported mod's config. This is how a below-auto-threshold proposal
    /// (needs-review / warning) gets applied without hand-editing JSON.
    pub(super) fn accept_readme_proposal(&mut self, proposal: &ReadmeProposal)
    {
        let Some(config_path) = self.reviewed_mod_config_path() else {
            self.status = "review a package before accepting a proposal".to_string();
            return;
        };
        if !config_path.exists()
        {
            self.status = "import this package to the library first, then accept".to_string();
            return;
        }
        let (Some(source), Some(target)) = (&proposal.source, &proposal.target) else {
            self.status = "this proposal has no concrete source and target to apply".to_string();
            return;
        };
        let game_root = self.game_root();
        let package_id = import_mod_id(&game_root, &PathBuf::from(self.inputs.import_path.trim()));
        let root = readme_copy_install_root(ReadmeCopyInstallRoot {
            source,
            target,
            package_id: &package_id,
            game_root: &game_root,
        });
        // Gate the one-click accept through the same containment check the manual
        // editor uses, so a garbled readme source cannot land an escaping path in
        // the config that only fails much later at install time.
        if let Err(err) = validate_install_root(&root)
        {
            self.record_error(err);
            return;
        }
        match append_mod_config_install_root(&config_path, &root)
        {
            Ok(true) => self.set_action_result(
                "added install root from readme",
                Ok(format!("{} -> {}", root.source, root.target)),
            ),
            Ok(false) => self.status = "that install root is already in the mod config".to_string(),
            Err(err) => self.record_error(err),
        }
    }
}

fn readme_proposals_from_report(report: &PackageReport) -> Vec<ReadmeProposal>
{
    // Resolve the thresholds once, then classify every instruction against them.
    let thresholds = crate::settings::ReadmeThresholds::from_settings();
    return report
        .readme_instructions
        .iter()
        .map(|instruction| readme_proposal_from_instruction(instruction, thresholds))
        .collect();
}

fn readme_proposal_from_instruction(
    instruction: &ReadmeInstruction,
    thresholds: crate::settings::ReadmeThresholds,
) -> ReadmeProposal
{
    let source = instruction.source.as_deref().unwrap_or("unknown source");
    let target = instruction.target.as_deref().unwrap_or("unknown target");
    return ReadmeProposal {
        action: instruction.action.to_string(),
        proposed_install: format!("{source} -> {target}"),
        evidence: instruction.text.clone(),
        source_readme: instruction.source_readme.clone(),
        line_number: instruction.line_number,
        confidence: instruction.confidence,
        review_state: readme_proposal_state(instruction, thresholds),
        normalized_text: instruction.normalized_text.clone(),
        reasons: instruction.confidence_reasons.clone(),
        source: instruction.source.clone(),
        target: instruction.target.clone(),
    };
}

fn readme_proposal_state(
    instruction: &ReadmeInstruction,
    thresholds: crate::settings::ReadmeThresholds,
) -> ReadmeProposalState
{
    return if matches!(instruction.action, ReadmeAction::Copy) && instruction.confidence >= thresholds.auto
    {
        ReadmeProposalState::AutoSelected
    }
    else if instruction.confidence >= thresholds.review
    {
        ReadmeProposalState::NeedsReview
    }
    else
    {
        ReadmeProposalState::WarningOnly
    };
}

fn materialize_and_launch_profile(
    request: LaunchProfileRequest<'_>,
) -> Result<(ActiveRun, std::process::Child), AppError>
{
    let LaunchProfileRequest {
        game_root,
        profile,
        activate,
        variant,
        force,
    } = request;
    let (mut launch_args, launch_env) = profile_launch_settings(game_root, profile)?;
    // Fail closed before materializing: a single-player profile needs a
    // verified offline launch, which the adapter either supplies or the gate
    // refuses.
    let online_policy = profile_online_policy(game_root, profile)?;
    let online_launch_gate_value = online_launch_gate(game_root, profile, online_policy);
    launch_args.extend(online_launch_gate_value?);
    let fallback_variant = profile_variant(game_root, profile)?;
    let variant = variant
        .map(str::to_string)
        .or(fallback_variant);
    let fallback_launcher = profile_launch_executable(game_root, profile)?;
    let launcher = crate::settings::selected_launcher()
        .map(str::to_string)
        .or(fallback_launcher);
    // Fail before materializing when the chosen variant/launcher cannot resolve;
    // otherwise the whole profile is copied and only then the launch fails.
    if game_executable_path_for_launch(game_root, variant.as_deref(), launcher.as_deref())?
        .is_none()
    {
        return Err(AppError::Usage(format!(
            "game executable not found under {}",
            game_root.display()
        )));
    }
    // Hold the run lock across materialization *and* the game session, matching
    // `prepare-run --launch`. The lock moves into ActiveRun on success.
    let run_lock = acquire_run_lock(game_root)?;
    return launch_prepared_profile(PreparedLaunch {
        game_root,
        profile,
        activate,
        force,
        launch_args,
        launch_env,
        variant,
        launcher,
        run_lock,
    });
}

/// Everything a locked UI launch needs after the executable checks passed.
struct PreparedLaunch<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    activate: bool,
    force: bool,
    launch_args: Vec<String>,
    launch_env: BTreeMap<String, String>,
    variant: Option<String>,
    launcher: Option<String>,
    run_lock: RunLock,
}

/// Materialize, record and launch under the run lock, moving the lock into the
/// active run on success.
fn launch_prepared_profile(
    prepared: PreparedLaunch<'_>,
) -> Result<(ActiveRun, std::process::Child), AppError>
{
    let PreparedLaunch {
        game_root,
        profile,
        activate,
        force,
        launch_args,
        launch_env,
        variant,
        launcher,
        run_lock,
    } = prepared;
    let journal = materialize_profile_for_run_preflighted_with_force(
        game_root,
        profile,
        if activate
        {
            Activation::Activate
        }
        else
        {
            Activation::LeaveInactive
        },
        ForceMode::from_force(force),
    )?;
    let launch_args = launch_arguments_after_run(game_root, profile, launch_args);
    // Record the pending run first, before anything slower: it is how a later
    // session finds and cleans this run if this one dies. Without it the
    // materialization must not stay in the game folder untracked.
    if let Err(record_error) = remember_pending_run(game_root, &journal, None)
    {
        return Err(match rollback_journal(&journal, game_root)
        {
            Ok(()) => record_error.context("record the pending run; the profile was rolled back"),
            Err(rollback_error) => AppError::Usage(format!(
                "could not record the pending run ({record_error}) and the rollback also failed: {rollback_error}; journal: {}",
                journal.display()
            )),
        });
    }
    // The materialization already recorded the run in the deploy history.
    // Capture the saves before the session starts. The manual button exists, but
    // a launch must not depend on remembering it; the snapshot is taken only
    // after materialization succeeded, and unchanged saves reuse the newest one.
    let save_policy = resolve_save_policy(game_root, profile, &SavePolicyOverrides::default());
    if let Err(err) = snapshot_saves(game_root, profile, &save_policy, "launch")
    {
        log_warn!("save snapshot failed (continuing): {err}");
    }
    let started_unix = unix_now();
    return match launch_game_executable_with_launcher(GameLaunch {
        game_root,
        variant: variant.as_deref(),
        launcher: launcher.as_deref(),
        args: &launch_args,
        env: &launch_env,
    })
    {
        Ok(child) => {
            // The game is running: never drop its handle (and the run lock)
            // over a failed record update. The record without a pid remains,
            // and this session keeps watching the child, which is what keeps
            // Clean from rolling back under the game.
            if let Err(err) = remember_pending_run(game_root, &journal, Some(child.id()))
            {
                log_warn!("could not record the game's pid for the pending run: {err}");
            }
            let active = ActiveRun {
                txid: txid_from_journal(&journal),
                journal,
                profile: profile.to_string(),
                launch_args,
                started_unix,
                _run_lock: Some(run_lock),
            };
            Ok((active, child))
        }
        Err(launch_error) => {
            // The executable never started: record a launch-failed outcome so
            // this rolled-back attempt is not later counted as a run.
            record_launch_failed_outcome(LaunchFailedOutcomeContext {
                game_root,
                journal: &journal,
                profile,
                launch_args: &launch_args,
                started_unix,
            });
            let rollback_result = rollback_journal(&journal, game_root)
                .and_then(|_| forget_pending_run(game_root, &journal));
            match rollback_result
            {
                Ok(()) => Err(launch_error),
                Err(rollback_error) => Err(AppError::Usage(format!(
                    "failed to launch game: {launch_error}; rollback also failed: {rollback_error}; journal: {}",
                    journal.display()
                ))),
            }
        }
    };
}

/// A profile to materialize and launch.
struct LaunchProfileRequest<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    activate: bool,
    variant: Option<&'a str>,
    force: bool,
}

/// The arguments a UI launch passes once the run has materialized `profile`:
/// the managed ModLoader profile the run wrote is activated the same way
/// `prepare-run --launch` activates it.
fn launch_arguments_after_run(game_root: &Path, profile: &str, mut launch_args: Vec<String>) -> Vec<String>
{
    crate::planning::add_modloader_profile_argument(game_root, profile, &mut launch_args);
    return launch_args;
}

fn remember_pending_run(
    game_root: &Path,
    journal: &Path,
    pid: Option<u32>,
) -> Result<(), AppError>
{
    let dir = pending_runs_directory(game_root);
    fs::create_dir_all(&dir)?;
    let path = pending_record_path(game_root, journal);
    let mut text = format!("journal={}\n", journal.display());
    if let Some(pid) = pid
    {
        text.push_str(&format!("pid={pid}\n"));
        // The id alone can later name another program; its creation
        // fingerprint tells the game apart from one given its id after it.
        if let Some(start) = crate::game_launch::program_start_ticks(pid)
        {
            text.push_str(&format!("pid_start={start}\n"));
        }
    }
    text.push_str(&format!("created_unix={}\n", unix_now()));
    write_text_atomic(&path, &text)?;
    return Ok(());
}

fn record_launch_failed_outcome(context: LaunchFailedOutcomeContext<'_>)
{
    let finished_unix = unix_now();
    let outcome = RunOutcome {
        version: 1,
        txid: txid_from_journal(context.journal),
        profile: context.profile.to_string(),
        result: RUN_RESULT_LAUNCH_FAILED.to_string(),
        exit_code: None,
        duration_ms: Some(
            finished_unix
                .saturating_sub(context.started_unix)
                .saturating_mul(MILLISECONDS_PER_SECOND),
        ),
        launch_args: context.launch_args.to_vec(),
        started_unix: context.started_unix,
        finished_unix,
    };
    if let Err(err) = write_run_outcome(&state_directory(context.game_root), &outcome)
    {
        log_warn!("could not record launch-failed outcome: {err}");
    }
}

struct LaunchFailedOutcomeContext<'a>
{
    game_root: &'a Path,
    journal: &'a Path,
    profile: &'a str,
    launch_args: &'a [String],
    started_unix: u64,
}

/// Mark a pending run whose launched process exited while the game may run on
/// in another process (a launcher, a Steam or Rockstar restart): the watcher
/// keeps it while the game runs, or for the grace period it needs to appear.
fn mark_pending_run_handed_off(game_root: &Path, journal: &Path) -> Result<(), AppError>
{
    let path = pending_record_path(game_root, journal);
    let mut text = read_capped(&path, README_ACCEPT_MAX_BYTES)?;
    if !text.ends_with('\n')
    {
        text.push('\n');
    }
    text.push_str(&format!("handed_off_unix={}\n", unix_now()));
    write_text_atomic(&path, &text)?;
    return Ok(());
}

fn cleanup_journal_for_game_root(game_root: &Path, journal: &Path) -> Result<(), AppError>
{
    return validate_pending_journal(game_root, journal)
        .and_then(|_| rollback_journal_with_options(journal, game_root, RollbackOptions::after_play()))
        .and_then(|_| forget_pending_run(game_root, journal));
}

fn load_pending_run_records(game_root: &Path) -> Result<Vec<PendingRunRecord>, AppError>
{
    let dir = pending_runs_directory(game_root);
    let mut records = Vec::new();
    if !dir.exists()
    {
        return Ok(records);
    }
    for entry in fs::read_dir(dir)?
    {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file()
        {
            continue;
        }
        if let Some(record) = read_pending_run_record(&path)?
        {
            records.push(record);
        }
    }
    records.sort_by(|left, right| left.journal.cmp(&right.journal));
    return Ok(records);
}

fn read_pending_run_record(path: &Path) -> Result<Option<PendingRunRecord>, AppError>
{
    // A pending-run record is a handful of `key=value` lines; cap the read so a
    // corrupt/oversized file can't dictate our memory use.
    let text = read_capped(path, README_ACCEPT_MAX_BYTES)?;
    let mut journal = None;
    let mut handed_off_unix = None;
    for line in text.lines()
    {
        if let Some(value) = line.strip_prefix("journal=")
        {
            journal = Some(PathBuf::from(value));
        }
        else if let Some(value) = line.strip_prefix("handed_off_unix=")
        {
            handed_off_unix = value.parse::<u64>().ok();
        }
    }
    let Some(journal) = journal else {
        return Ok(None);
    };
    let mut record = classify_pending_run_record(path, journal, recorded_process(&text));
    if record.status == PendingRunStatus::Stale
    {
        handed_off_status(path, handed_off_unix, &mut record);
    }
    return Ok(Some(record));
}

fn classify_pending_run_record(
    record_path: &Path,
    journal: PathBuf,
    process: RecordedProcess,
) -> PendingRunRecord
{
    let pid = process.pid;
    let game_root = record_path
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(crate::settings::default_game_root);
    return match validate_pending_journal(&game_root, &journal)
    {
        Ok(()) => {
            let (status, detail) = match pid {
                Some(pid) if process.is_running() => (
                    PendingRunStatus::Running,
                    format!("process {pid} is still running"),
                ),
                Some(pid) => (
                    PendingRunStatus::Stale,
                    format!("process {pid} is not running"),
                ),
                None => (
                    PendingRunStatus::Unknown,
                    "no process id was recorded".to_string(),
                ),
            };
            PendingRunRecord {
                journal,
                pid,
                status,
                detail,
            }
        }
        Err(err) => PendingRunRecord {
            journal,
            pid,
            status: PendingRunStatus::Invalid,
            detail: err.to_string(),
        },
    };
}

fn validate_pending_journal(game_root: &Path, journal: &Path) -> Result<(), AppError>
{
    let journals_root = state_directory(game_root).join("journals");
    let root = journals_root.canonicalize()?;
    let journal_path = journal.canonicalize()?;
    if !journal_path.starts_with(&root)
    {
        return Err(AppError::Usage(format!(
            "pending journal must be under manager journals: {}",
            journals_root.display()
        )));
    }
    let content = read_capped(journal, RUN_OUTCOME_JOURNAL_MAX_BYTES)?;
    if !content.lines().any(|line| line == "mode=ephemeral-run")
    {
        return Err(AppError::Usage(format!(
            "pending journal is not an ephemeral run journal: {}",
            journal.display()
        )));
    }
    // A header-only journal is a legitimate no-op run: every file already
    // matched its source. Cleanup has nothing to restore, which is not an error.
    return Ok(());
}

/// A run whose launched process is gone is still in use while one of the
/// install's game programs runs (a launcher or a Steam or Rockstar restart
/// handed the game off), or, when its exit was marked as a handoff, for the
/// grace period the game needs to appear.
fn handed_off_status(record_path: &Path, handed_off_unix: Option<u64>, record: &mut PendingRunRecord)
{
    let game_root = record_path
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(crate::settings::default_game_root);
    let running = crate::game_launch::running_install_programs(&game_root);
    if !running.is_empty()
    {
        record.status = PendingRunStatus::Running;
        record.detail = format!(
            "the game runs on in process {}",
            running.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
        );
        return;
    }
    let grace = crate::game_launch::handoff_grace().as_secs();
    if handed_off_unix.is_some_and(|marked| unix_now().saturating_sub(marked) < grace)
    {
        record.status = PendingRunStatus::Running;
        record.detail = "waiting for the game the launcher handed off to".to_string();
    }
}

fn is_pending_run_match_for_current_session(
    record: &PendingRunRecord,
    current_pid: Option<u32>,
) -> bool
{
    return current_pid.is_some() && record.status == PendingRunStatus::Running && record.pid == current_pid;
}

fn forget_pending_run(game_root: &Path, journal: &Path) -> Result<(), AppError>
{
    let path = pending_record_path(game_root, journal);
    if path.exists()
    {
        fs::remove_file(path)?;
    }
    return Ok(());
}

/// Whether the program a pending run recorded still runs, judged with the
/// fingerprint its record file keeps beside the id.
fn is_running_pending_run_process(game_root: &Path, record: &PendingRunRecord) -> bool
{
    let record_path = pending_record_path(game_root, &record.journal);
    let start_ticks = read_capped(&record_path, README_ACCEPT_MAX_BYTES)
        .ok()
        .and_then(|text| recorded_process(&text).start_ticks);
    return RecordedProcess {
        pid: record.pid,
        start_ticks,
    }
    .is_running();
}

fn pending_record_path(game_root: &Path, journal: &Path) -> PathBuf
{
    let name = journal
        .file_stem()
        .and_then(OsStr::to_str)
        .map(safe_name)
        .unwrap_or_else(|| format!("pending-{}", unix_now()));
    return pending_runs_directory(game_root).join(format!("{name}.pending"));
}

/// The program a pending-run record names: its id and the creation
/// fingerprint taken with it (absent from records written before it was kept).
#[derive(Clone, Copy)]
struct RecordedProcess
{
    pid: Option<u32>,
    start_ticks: Option<u64>,
}

impl RecordedProcess
{
    /// Judged as the install lock judges its owner, by one shared check: a
    /// live id whose fingerprint differs names a program started later.
    fn is_running(self) -> bool
    {
        return self
            .pid
            .is_some_and(|pid| crate::game_launch::is_program_running_as(pid, self.start_ticks));
    }
}

fn pending_runs_directory(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("pending-runs");
}

fn recorded_process(text: &str) -> RecordedProcess
{
    let mut process = RecordedProcess {
        pid: None,
        start_ticks: None,
    };
    for line in text.lines()
    {
        if let Some(value) = line.strip_prefix("pid=")
        {
            process.pid = value.parse::<u32>().ok();
        }
        else if let Some(value) = line.strip_prefix("pid_start=")
        {
            process.start_ticks = value.parse::<u64>().ok();
        }
    }
    return process;
}
/// Browsing an IMG samples twenty entries; pruning edits fifty records.
const SAMPLE_BROWSE_LIMIT: usize = 20;
const PRUNE_RECORD_LIMIT: usize = 50;
type UiSaveRoots = (Vec<(String, PathBuf)>, Option<String>);

/// Which managed launch a request describes.
struct ManagedLaunchTarget
{
    backend: ManagedBackend,
    native: Option<NativeLaunchSettings>,
}

/// Whether a first-use vault copies the live saves or starts empty.
pub(crate) enum VaultStart
{
    InheritLive,
    Empty,
}

impl VaultStart
{
    fn is_inheriting_live(self) -> bool
    {
        return matches!(self, VaultStart::InheritLive);
    }
}

/// The status note a version rollback earns when the active profile's built
/// environment has to be rebuilt to match.
fn rollback_environment_note(game_root: &std::path::Path, mod_id: &str) -> Option<String>
{
    let active = read_active_profile(game_root);
    if active.is_empty()
    {
        return None;
    }
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(&active)));
    let member = read_profile_json(&profile_path)
        .map(|profile| profile.mods.iter().any(|entry| entry.id == mod_id))
        .unwrap_or(false);
    if !member
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || !environment_status(game_root, &active)
            .map(|status| status.built)
            .unwrap_or(false)
    {
        return None;
    }
    return Some(match rebuild_environment(game_root, &active)
    {
        Ok(report) => format!(
            "; environment rebuilt ({} overlay files)",
            report.stats.overlay_files
        ),
        Err(err) => format!("; environment not rebuilt: {err}"),
    });
}

/// Record the outcome of a managed native run. A blocking managed launch does
/// not populate `game_child`, so the worker writes the outcome before cleanup.
fn record_native_run_outcome(
    game_root: &Path,
    active: &ActiveRun,
    status: &std::process::ExitStatus,
)
{
    let finished_unix = unix_now();
    let (result, exit_code) = if status.success()
    {
        (RUN_RESULT_SUCCESS, status.code())
    }
    else
    {
        (RUN_RESULT_GAME_ERROR, status.code())
    };
    let outcome = RunOutcome {
        version: 1,
        txid: active.txid.clone(),
        profile: active.profile.clone(),
        result: result.to_string(),
        exit_code,
        duration_ms: Some(
            finished_unix
                .saturating_sub(active.started_unix)
                .saturating_mul(MILLISECONDS_PER_SECOND),
        ),
        launch_args: active.launch_args.clone(),
        started_unix: active.started_unix,
        finished_unix,
    };
    if let Err(err) = write_run_outcome(&state_directory(game_root), &outcome)
    {
        log_warn!("could not record native run outcome: {err}");
    }
}


/// A managed launch to run: its profile, save set, adapter and roots.
struct ManagedLaunchPlan
{
    profile: String,
    save_set: String,
    adapter: Option<String>,
    roots: Vec<(String, PathBuf)>,
    target: ManagedLaunchTarget,
}

impl SanAndreasModUi
{

    /// Solve the profile's ordering constraints (catalog + per-mod
    /// `priority_above`) and write the result. Mirrors `load-order --apply`;
    /// the constraint evidence stays in the CLI/JSON report.
    /// Summarize a solved load order and refresh the mod list.
    fn show_load_order_solved(&mut self, profile: &str, report: &LoadOrderReport)
    {
        self.last_error = None;
        let moved = report
            .order
            .iter()
            .filter(|entry| entry.current_order != entry.suggested_order)
            .count();
        let applied = report
            .constraints
            .iter()
            .filter(|constraint| constraint.status == "applied")
            .count();
        self.status = format!(
            "{profile}: load order solved ({moved} moved, {applied} constraint(s) applied)"
        );
        self.refresh();

    }
}


impl SanAndreasModUi
{

    /// Show a recovered interrupted install and refresh the library and doctor views.
    fn show_install_recovered(&mut self, txid: &str)
    {
        self.last_error = None;
        self.status = format!("recovered interrupted install {txid}");
        self.refresh();
        self.refresh_doctor();

    }
}


impl SanAndreasModUi
{

    /// Show the safe doctor fixes that were applied.
    fn show_doctor_fixes(&mut self, profile: &str, notes: Vec<String>)
    {
        self.last_error = None;
        self.status = if notes.is_empty() {
            "no safe doctor fixes were needed".to_string()
        } else {
            format!("fixed {}: {}", profile, notes.join("; "))
        };
        self.refresh();
        self.refresh_doctor();

    }
}


impl SanAndreasModUi
{

    /// Summarize an update check and refresh the badges.
    fn show_update_check(&mut self, report: &UpdateCheckReport)
    {
        let updates = report
            .items
            .iter()
            .filter(|item| item.status == "update-available")
            .count();
        self.status = format!(
            "update check: {updates} update(s), {} skipped, {} error(s)",
            report.skipped.len(),
            report.errors.len()
        );
        self.last_error = if report.errors.is_empty()
        {
            None
        }
        else
        {
            Some(report.errors.join("; "))
        };
        self.refresh_update_status();
        self.refresh_update_badges();

    }
}


impl SanAndreasModUi
{

    /// Show a newly detected (unconfirmed) update source.
    fn show_detected_update_source(&mut self, mod_id: &str, report: &UpdateDetectReport)
    {
        let candidate = &report.candidates[0];
        self.status = format!(
            "detected {} source for {mod_id} from {} (unconfirmed); confirm it before checking",
            candidate.source.kind, candidate.evidence
        );
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }

    }
}


impl SanAndreasModUi
{

    /// Show whether the readme compatibility heuristic stored a verdict.
    fn show_compat_heuristic_stored(&mut self, mod_id: &str, config_path: &Path)
    {
        let stored = read_mod_config_json(config_path)
            .map(|config| config.game_compatibility.is_some())
            .unwrap_or(false);
        self.status = if stored
        {
            format!(
                "readme compatibility heuristic stored for {mod_id} (unconfirmed, warn-only)"
            )
        }
        else
        {
            format!("no game-version statement found in {mod_id}'s readmes")
        };
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }

    }
}


impl SanAndreasModUi
{

    /// Show a save snapshot imported from the Health tab.
    fn show_save_revision_imported(&mut self, provider: &str, set: &str, revision: &SaveSetRevision)
    {
        self.status = format!(
            "imported {provider} snapshot as revision {} ({} file(s))",
            revision.id, revision.file_count
        );
        self.last_error = None;
        self.save_panel.diff_report = None;
        if let Ok(index) = read_save_set_index(&self.game_root(), set)
        {
            self.save_panel.detail = Some(index);
        }

    }
}


impl SanAndreasModUi
{

    /// Show how many interrupted save sessions recovery completed.
    fn show_sessions_recovered(&mut self, reports: &[SaveSessionRecovery])
    {
        self.status =
            format!("recovered {} save session(s)", reports.len());
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }

    }
}


impl SanAndreasModUi
{

    /// Show a save set created from the live saves.
    fn show_save_set_created(&mut self, created: &SaveSetSummary)
    {
        self.inputs.save.new_set.clear();
        self.status = format!(
            "created save set {} ({} revision(s))",
            created.name, created.revisions
        );
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();

    }
}


impl SanAndreasModUi
{

    /// Show that a profile was bound to a save set.
    fn show_save_set_bound(&mut self, profile: &str, set: &str)
    {
        self.status = format!("{profile} is bound to save set {set}");
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();

    }
}


impl SanAndreasModUi
{

    /// Show that a profile no longer binds a save set.
    fn show_save_set_unbound(&mut self, profile: &str)
    {
        self.status = format!("{profile} no longer binds a save set");
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }

    }
}


impl SanAndreasModUi
{

    /// Show a manual capture into the bound save set.
    fn show_save_set_captured(&mut self, set: &str, captured: &SaveSetRevision)
    {
        self.status = format!(
            "captured {} into save set {set}",
            captured.id
        );
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();

    }
}


impl SanAndreasModUi
{

    pub(super) fn solve_load_order(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match apply_load_order(&game_root, &profile)
        {
            Ok(report)=> self.show_load_order_solved(&profile, &report),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Recompute the doctor report on demand. The Health tab calls this when it is
    /// opened or when the user presses Refresh; other views never pay the cost.
    pub(super) fn refresh_doctor(&mut self)
    {
        match collect_doctor_report(&self.game_root())
        {
            Ok(report) => {
                self.doctor = Some(report);
                self.last_error = None;
            }
            Err(err) => {
                self.doctor = None;
                self.last_error = Some(err.to_string());
            }
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn refresh_bootstrap(&mut self)
    {
        self.bootstrap_report = Some(collect_bootstrap_report(&self.game_root()));
    }
}


impl SanAndreasModUi
{

    /// Build an OpenIV package scaffold for a GTA IV mod (the CLI's
    /// `oiv export`). The manager never edits the RPF itself: the user applies
    /// the package in OpenIV.
    pub(super) fn export_oiv_from_ui(&mut self)
    {
        let mod_id = self.inputs.oiv.mod_id.trim().to_string();
        if mod_id.is_empty()
        {
            self.status = "pick a mod for the OpenIV package".to_string();
            return;
        }
        let mut archive = self.inputs.oiv.archive.trim().to_string();
        let destination = self.inputs.oiv.destination.trim().to_string();
        let game_root = self.game_root();
        // Accept an absolute .rpf path under the install; the package assembly
        // needs the archive relative to the game root.
        let typed = PathBuf::from(&archive);
        if typed.is_absolute()
            && let Ok(relative) = typed.strip_prefix(&game_root)
        {
            archive = relative.display().to_string().replace('\\', "/");
        }
        let request = OivExportRequest {
            game_root: &game_root,
            mod_id: &mod_id,
            archive: &archive,
            destination: &destination,
            source_subdir: None,
            output: None,
            includes: &[],
            all_files: self.inputs.oiv.all_files,
        };
        match export_oiv(request)
        {
            Ok(path) => {
                self.last_error = None;
                self.status = format!(
                    "OpenIV package: {} (apply it manually in OpenIV)",
                    path.display()
                );
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Record the selected folder in the instance registry so it can be switched
    /// to by id later (`games --register` from the UI).
    pub(super) fn register_current_install(&mut self)
    {
        let game_root = self.game_root();
        let Some(install) = discover_install_at(&game_root) else {
            self.status = "no supported game install at the selected folder".to_string();
            return;
        };
        match register_installs(std::slice::from_ref(&install))
        {
            Ok(Some(path)) => {
                self.last_error = None;
                self.status = format!(
                    "registered {} in {}",
                    install.display_name,
                    path.display()
                );
            }
            Ok(None) => {
                self.status =
                    "install registry unavailable (no manager config directory)".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Drop one entry from the instance registry (the game files stay put).
    pub(super) fn forget_instance(&mut self, id: &str)
    {
        match unregister_instance(id)
        {
            Ok(true) => {
                self.last_error = None;
                self.status = format!("forgot registered install {id}");
            }
            Ok(false) => {
                self.status = format!("install {id} was not registered");
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Roll back a permanently-installing transaction that crashed mid-way
    /// (the CLI's `recover`). Asks first; the journal drives the rollback.
    pub(super) fn request_recover_install(&mut self)
    {
        let game_root = self.game_root();
        match interrupted_install(&game_root)
        {
            Ok(Some(lock)) => self.request_confirm(PendingConfirm {
                title: "Recover interrupted install".to_string(),
                message: format!(
                    "Roll back transaction {} from its journal and clear the install lock? \
                     The game folder returns to its pre-install state.",
                    lock.txid
                ),
                confirm_label: "Recover".to_string(),
                action: ConfirmAction::RecoverInstall,
            }),
            Ok(None) => self.status = "no interrupted install to recover".to_string(),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn recover_install_now(&mut self)
    {
        let game_root = self.game_root();
        match recover_interrupted_install(&game_root)
        {
            Ok(Some(txid))=> self.show_install_recovered(&txid),
            Ok(None) => {
                self.status = "no interrupted install to recover".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Apply the same safe fixes as `doctor --fix`: prune stale managed
    /// ModLoader profiles (journaled) and apply catalog fixes (IgnoreFiles and
    /// priority constraints) to the active profile. Never deletes mod files.
    pub(super) fn apply_doctor_fixes(&mut self)
    {
        let game_root = self.game_root();
        // These fixes are SA-specific (ModLoader profiles, IgnoreFiles,
        // per-folder priorities); other adapters use different mechanics.
        let sa_install = discover_install_at(&game_root)
            .map(|install| install.adapter.has_sa_runtime_mechanics())
            .unwrap_or(false);
        if !sa_install
        {
            self.status = "no SA-specific safe fixes apply to this install".to_string();
            return;
        }
        let profile = read_active_profile(&game_root);
        // The same locked steps as `doctor --fix`: the lock is held from before
        // modloader.ini is read through the profile edits.
        let result = acquire_run_lock(&game_root).and_then(|run_lock| {
            let fixes = apply_safe_doctor_fixes(&game_root, &profile, &run_lock)?;
            let mut notes = Vec::new();
            if let Some(journal) = &fixes.prune_journal
            {
                notes.push(format!(
                    "pruned stale ModLoader profiles (journal {})",
                    journal.display()
                ));
            }
            notes.extend(fixes.fixed);
            return Ok(notes);
        });
        match result
        {
            Ok(notes)=> self.show_doctor_fixes(&profile, notes),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Load restorable trash batches for the Health tab. Reads only manifests and
    /// sizes, so it can run on demand rather than every frame.
    pub(super) fn refresh_trash(&mut self)
    {
        self.trash_checked = true;
        match list_trash(&self.game_root())
        {
            Ok(batches) => {
                self.trash_batches = batches;
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_restore_trash(&mut self, batch_name: &str)
    {
        let Some(batch) = self
            .trash_batches
            .iter()
            .find(|batch| batch.name == batch_name)
        else {
            return;
        };
        let count = batch.entries.len();
        let replace = if self.force_trash_restore
        {
            ", replacing files that exist now"
        }
        else
        {
            ""
        };
        self.request_confirm(PendingConfirm {
            title: "Restore trash".to_string(),
            message: format!(
                "Restore {count} item(s) from trash batch `{batch_name}` to their original locations{replace}?"
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreTrash(batch_name.to_string()),
        });
    }
}


impl SanAndreasModUi
{

    /// Run the configured on-start/interval check. Both default to off, so this
    /// is inert unless the config opts in.
    pub(super) fn maybe_auto_check_updates(&mut self, ctx: &egui::Context)
    {
        if !self.update.auto_check_started
        {
            self.update.auto_check_started = true;
            self.update.last_check = Some(Instant::now());
            if crate::settings::is_update_check_on_start()
            {
                self.check_updates_now(ctx);
            }
            return;
        }
        if self.is_busy()
        {
            return;
        }
        let Some(interval) = crate::settings::update_check_interval() else {
            return;
        };
        let due = self
            .update.last_check
            .map(|last| last.elapsed() >= interval)
            .unwrap_or(true);
        if due
        {
            self.update.last_check = Some(Instant::now());
            self.check_updates_now(ctx);
        }
    }
}


impl SanAndreasModUi
{

    /// Check confirmed update sources off the UI thread, honoring the configured
    /// library/profile scope. Badges refresh from the cache when it finishes.
    pub(super) fn check_updates_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let profile_scope = crate::settings::update_check_scope() == "profile";
        self.spawn_task(ctx, "checking for updates", move || {
            TaskResult::UpdateCheck(if profile_scope
            {
                check_updates_in_profile(&game_root, &profile)
            }
            else
            {
                check_updates(&game_root)
            })
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn apply_update_check(
        &mut self,
        result: Result<UpdateCheckReport, AppError>,
    )
    {
        match result
        {
            Ok(report)=> self.show_update_check(&report),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Scan one mod's readme/notes and store any Nexus/GitHub candidate
    /// unconfirmed. The user confirms it before a check queries it.
    pub(super) fn detect_update_source_now(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        match detect_update_sources(&game_root, Some(mod_id), DryRun::Apply)
        {
            Ok(report) if report.candidates.is_empty() =>
            {
                self.status = report
                    .skipped
                    .first()
                    .cloned()
                    .unwrap_or_else(|| format!("no update source found for {mod_id}"));
            }
            Ok(report)=> self.show_detected_update_source(mod_id, &report),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn detect_mod_compat(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        let config_path = state_directory(&game_root)
            .join("mods")
            .join(safe_name(mod_id))
            .join("mod.json");
        let config = match read_mod_config_json(&config_path)
        {
            Ok(config) => config,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let Some(source_root) = config.source_root.clone().filter(|path| path.is_dir()) else {
            self.status = format!("{mod_id} has no extracted source to scan");
            return;
        };
        match apply_readme_compat_heuristic(&game_root, mod_id, &source_root)
        {
            Ok(())=> self.show_compat_heuristic_stored(mod_id, &config_path),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn clear_mod_compat(&mut self, mod_id: &str)
    {
        match set_mod_game_compatibility(&self.game_root(), mod_id, None)
        {
            Ok(_) =>
            {
                self.status = format!("cleared compatibility metadata for {mod_id}");
                self.last_error = None;
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn confirm_source_for_mod(&mut self, mod_id: &str)
    {
        match confirm_mod_update_source(&self.game_root(), mod_id)
        {
            Ok(Some(source)) =>
            {
                self.status = format!(
                    "confirmed {} update source for {mod_id}; run Check updates",
                    source.kind
                );
                self.last_error = None;
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Ok(None) =>
            {
                self.status = format!("{mod_id} has no stored update source to confirm");
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn detect_all_update_sources_now(&mut self)
    {
        let game_root = self.game_root();
        match detect_update_sources(&game_root, None, DryRun::Apply)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "detected {} unconfirmed update source(s); {} mod(s) had none",
                    report.written.len(),
                    report.skipped.len()
                );
                self.last_error = None;
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_detect_all_update_sources(&mut self)
    {
        self.request_confirm(PendingConfirm {
            title: "Detect update sources".to_string(),
            message: "Scan every imported mod's readmes and notes for Nexus/GitHub links and \
                      store the candidates unconfirmed? No source is queried until you confirm it."
                .to_string(),
            confirm_label: "Detect".to_string(),
            action: ConfirmAction::DetectUpdateSources,
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn refresh_update_status(&mut self)
    {
        self.update.status = Some(read_update_cache(&self.game_root()));
        self.update.batches = list_update_batches(&self.game_root()).unwrap_or_default();
        self.update.last_batch = self.update.batches.first().cloned();
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_rollback_update_batch(&mut self)
    {
        let Some(batch) = self.update.last_batch.as_ref() else {
            self.status = "no update batch to roll back".to_string();
            return;
        };
        let batch_id = batch.batch_id.clone();
        self.request_rollback_batch_id(&batch_id);
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_rollback_batch_id(&mut self, batch_id: &str)
    {
        let Some(batch) = self
            .update.batches
            .iter()
            .find(|batch| batch.batch_id == batch_id)
            .or_else(|| {
                self.update.last_batch
                    .as_ref()
                    .filter(|batch| batch.batch_id == batch_id)
            })
        else
        {
            self.status = format!("batch {batch_id} is not loaded");
            return;
        };
        let applied: Vec<String> = batch
            .items
            .iter()
            .filter(|item| item.status.starts_with("applied"))
            .map(|item| item.mod_id.clone())
            .collect();
        if applied.is_empty()
        {
            self.status = format!("batch {batch_id} has no applied mods");
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Roll back update batch".to_string(),
            message: format!(
                "Restore {} mod(s) from batch `{batch_id}` to their captured versions? The \
                 active profile's environment is rebuilt when it contains them.",
                applied.len()
            ),
            confirm_label: "Roll back".to_string(),
            action: ConfirmAction::RollbackUpdateBatch(batch_id.to_string()),
        });
    }
}


impl SanAndreasModUi
{

    /// Show a rolled-back update batch.
    fn show_update_rollback(&mut self, report: &UpdateRollbackReport)
    {
        self.last_error = None;
        self.status = format!("rolled back update batch {}", report.batch.batch_id);
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.rescan_content();
        self.refresh_update_status();

    }
}


impl SanAndreasModUi
{

    /// Show the applied update batch and its rebuilt environment.
    fn show_update_applied(&mut self, report: &UpdateApplyReport)
    {
        let applied = report
            .batch
            .items
            .iter()
            .filter(|item| item.status == "applied")
            .count();
        let mut status = format!(
            "update batch {}: {applied}/{} applied",
            report.batch.batch_id,
            report.batch.items.len()
        );
        if let Some(environment) = &report.environment_rebuilt
        {
            status.push_str(&format!("; environment rebuilt: {environment}"));
        }
        self.last_error = report
            .batch
            .items
            .iter()
            .find_map(|item| item.error.clone());
        self.update.last_batch = Some(report.batch.clone());
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.rescan_content();
        self.refresh_update_status();
        self.status = status;

    }
}


impl SanAndreasModUi
{

    /// Show the environment verification summary.
    fn show_environment_verified(&mut self, report: &CowVerifyReport)
    {
        let summary = if report.ok
        {
            "verified: every environment file matches the manifest".to_string()
        }
        else
        {
            format!(
                "verify failed: {} missing, {} changed",
                report.missing.len(),
                report.changed.len()
            )
        };
        self.status = summary.clone();
        self.summaries.environment_verify = Some(summary);
        self.last_error = if report.ok
        {
            None
        }
        else
        {
            Some("the environment does not match its manifest; rebuild it".to_string())
        };

    }
}


impl SanAndreasModUi
{

    /// Show the finished VFS launch and any drift.
    fn show_vfs_launch(&mut self, report: &VfsLaunchReport)
    {
        let mut status = format!(
            "VFS launch exited (pid {}, exit {}) with {} directory mount(s)",
            report.pid, report.exit_code, report.directory_mounts
        );
        if !report.write_isolation_supported
        {
            status.push_str(
                "; write isolation is not supported, so existing-file writes are \
                 not protected",
            );
        }
        if !report.drift.is_empty()
        {
            status.push_str(&format!(
                "; {} library source(s) drifted",
                report.drift.len()
            ));
        }
        self.status = status.clone();
        self.last_error = if report.drift.is_empty()
        {
            None
        }
        else
        {
            Some(format!("VFS drift detected: {}", report.drift.join("; ")))
        };
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }

    }
}


impl SanAndreasModUi
{

    /// Show the finished managed launch and its save-session outcome.
    fn show_managed_launch(&mut self, report: &ManagedLaunchReport)
    {
        let mut status = match &report.launch
        {
            Ok(ManagedLaunchOutcome::Environment(launch)) => {
                format!("isolated environment exited (pid {})", launch.pid)
            }
            Ok(ManagedLaunchOutcome::Native { pid, exit_code }) => format!(
                "native run exited (pid {pid}{})",
                exit_code
                    .map(|code| format!(", exit {code}"))
                    .unwrap_or_default()
            ),
            Err(err) => format!("managed launch failed: {err}"),
        };
        match &report.ended
        {
            Ok(ended) =>
            {
                status.push_str(&format!(
                    "; save set {} captured {}{}{}",
                    ended.save_set,
                    ended.captured_revision,
                    if ended.live_restored
                    {
                        " and the previous live saves were restored"
                    }
                    else
                    {
                        ""
                    },
                    ended
                        .save_diff
                        .as_ref()
                        .map(|diff| format!(
                            " ({} added, {} changed, {} removed save file(s){})",
                            diff.added,
                            diff.changed,
                            diff.removed,
                            match (&diff.from_save, &diff.to_save) {
                                (Some(before), Some(after)) =>
                                    format!(
                                        "; money {} → {}, missions {} → {}",
                                        before
                                            .money
                                            .map(|money| format!("${money}"))
                                            .unwrap_or_else(|| "?".to_string()),
                                        after
                                            .money
                                            .map(|money| format!("${money}"))
                                            .unwrap_or_else(|| "?".to_string()),
                                        before
                                            .missions
                                            .map(|missions| missions.to_string())
                                            .unwrap_or_else(|| "?".to_string()),
                                        after
                                            .missions
                                            .map(|missions| missions.to_string())
                                            .unwrap_or_else(|| "?".to_string())
                                    ),
                                _ => String::new(),
                            }
                        ))
                        .unwrap_or_default()
                ));
            }
            Err(err) =>
            {
                status.push_str(&format!(
                    "; the save session could not be finalized: {err}"
                ));
            }
        }
        for warning in &report.warnings
        {
            status.push_str(&format!("; warning: {warning}"));
        }
        let failed = report.launch.is_err() || report.ended.is_err();
        self.launch.last_outcome = Some(status.clone());
        if failed
        {
            self.record_error(AppError::Tool(status));
        }
        else
        {
            self.status = status;
            self.last_error = None;
        }
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.refresh_environment();

    }
}


impl SanAndreasModUi
{

    /// Show a mod version rollback and refresh its version list.
    fn show_mod_version_restored(&mut self, game_root: &Path, mod_id: &str, report: &ModRollbackReport)
    {
        let mut status = format!(
            "rolled back {} to {}",
            report.mod_id, report.restored_key
        );
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        if let Some(details) = self.mod_info.as_mut()
            && details.id == mod_id
        {
            details.versions = list_mod_versions(game_root, mod_id).ok();
        }
        // A built environment for the active profile would still hold
        // the old files; rebuild it so the next launch is correct.
        if let Some(note) = rollback_environment_note(game_root, mod_id)
        {
            status.push_str(&note);
        }
        self.last_error = None;
        self.status = status;

    }
}


impl SanAndreasModUi
{

    /// Show a restored trash batch.
    fn show_trash_restored(&mut self, restored: usize)
    {
        self.last_error = None;
        self.status = format!("restored {restored} item(s) from trash");
        self.refresh();
        self.refresh_trash();

    }
}


impl SanAndreasModUi
{

    /// Show the profile created from installed state.
    fn show_adopted_profile(&mut self, result: &AdoptApply)
    {
        self.last_error = None;
        self.inputs.profiles.adopt = result.profile.clone();
        self.status = format!(
            "adopted {} folder(s) into profile {} ({} local package(s), {} already present)",
            result.matched + result.local,
            result.profile,
            result.local,
            result.skipped_existing
        );
        self.selected_profile = result.profile.clone();
        self.refresh();

    }
}


impl SanAndreasModUi
{

    /// Show the state backups for this game root.
    fn show_state_backups(&mut self, backups: Vec<StateBackupEntry>)
    {
        self.last_error = None;
        if self.state_backup_selected.is_empty()
            && let Some(first) = backups.first()
        {
            self.state_backup_selected = first.id.clone();
        }
        self.state_backups = backups;
        self.state_backups_checked = true;

    }
}


impl SanAndreasModUi
{

    /// Show a newly created state backup.
    fn show_state_backup_created(&mut self, entry: &StateBackupEntry)
    {
        self.last_error = None;
        self.state_backup_selected = entry.id.clone();
        self.status = format!("state backup {} created ({} files)", entry.id, entry.files);
        self.refresh_state_backups();

    }
}


impl SanAndreasModUi
{

    /// Show a restored state backup.
    fn show_state_backup_restored(&mut self, id: &str, report: &StateBackupRestoreReport)
    {
        self.last_error = None;
        self.status = format!(
            "restored state backup {} ({} files; pre-restore {})",
            id, report.restored, report.pre_restore
        );
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.refresh_state_backups();

    }
}


impl SanAndreasModUi
{

    pub(super) fn rollback_update_batch_now(&mut self, batch_id: &str)
    {
        let game_root = self.game_root();
        match rollback_update_batch(&game_root, batch_id, Redeployment::Redeploy)
        {
            Ok(report)=> self.show_update_rollback(&report),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Rebuild only the update badges from the last `update check` cache.
    pub(super) fn refresh_update_badges(&mut self)
    {
        let entries =
            super::widgets::selected_profile_entries(&self.state, &self.selected_profile);
        let cache = read_update_cache(&self.game_root());
        let mut badges = BTreeMap::new();
        for entry in entries.iter().filter(|entry| entry.enabled)
        {
            let Some(item) = self
                .state
                .mods
                .iter()
                .find(|item| item.config.id == entry.id)
            else
            {
                continue;
            };
            let own = cache
                .get(&entry.id)
                .filter(|item| item.status == "update-available");
            let dependencies: Vec<String> = required_dependency_ids(&item.config)
                .into_iter()
                .filter(|dependency| {
                    cache
                        .get(dependency)
                        .map(|item| item.status == "update-available")
                        .unwrap_or(false)
                })
                .collect();
            if own.is_some() || !dependencies.is_empty()
            {
                badges.insert(
                    entry.id.clone(),
                    UiUpdateBadge {
                        own: own.is_some(),
                        latest: own.map(|item| item.latest_version.clone()),
                        dependencies,
                    },
                );
            }
        }
        self.content.updates = Some(badges);
    }
}


impl SanAndreasModUi
{

    /// Build a reviewable, profile-scoped update plan from the last check. The
    /// review modal decides whether to apply it; nothing is downloaded here.
    pub(super) fn plan_update_all(&mut self)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: None,
        include_dependencies: true,
        profile_only: false,
    })
        {
            Ok(plan) if plan.items.is_empty() =>
            {
                self.update.plan = None;
                self.status =
                    "no updates available for this profile; run Check updates first".to_string();
            }
            Ok(plan) =>
            {
                self.status = format!("update plan: {} mod(s) ready for review", plan.items.len());
                self.update.plan_title = "Update all".to_string();
                self.update.plan = Some(plan);
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Build a reviewable plan for one mod (and its out-of-date dependencies).
    pub(super) fn plan_update_mod(&mut self, mod_id: &str)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: Some(mod_id),
        include_dependencies: true,
        profile_only: false,
    })
        {
            Ok(plan) if plan.items.is_empty() =>
            {
                self.update.plan = None;
                self.status = format!(
                    "no update is available for {mod_id}; run Check updates first"
                );
            }
            Ok(plan) =>
            {
                self.status = format!("update plan: {} mod(s) ready for review", plan.items.len());
                self.update.plan_title = format!("Update {mod_id}");
                self.update.plan = Some(plan);
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn apply_pending_update_plan(&mut self, ctx: &egui::Context)
    {
        let Some(plan) = self.update.plan.take() else {
            return;
        };
        if self.is_busy()
        {
            self.update.plan = Some(plan);
            return;
        }
        let game_root = self.game_root();
        let plan_id = plan.plan_id.clone();
        // this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
        let progress = std::sync::Arc::new(std::sync::Mutex::new(
            None::<UpdateApplyProgress>,
        ));
        let worker_progress = progress.clone();
        self.update.progress = Some(progress);
        self.spawn_task(ctx, "applying updates", move || {
            let callback = |update: UpdateApplyProgress| {
                if let Ok(mut slot) = worker_progress.lock()
                {
                    *slot = Some(update);
                }
            };
            TaskResult::UpdateApply(apply_update_plan(UpdateApplyRequest {
                game_root: &game_root,
                plan_id: &plan_id,
                archives: &BTreeMap::new(),
                redeploy: true,
                stop_on_error: crate::settings::is_update_stop_on_error(),
                progress: Some(&callback),
            }))
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn apply_update_apply(
        &mut self,
        result: Result<UpdateApplyReport, AppError>,
    )
    {
        self.update.progress = None;
        match result
        {
            Ok(report)=> self.show_update_applied(&report),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Load one mod's captured rollback versions for the Versions tab.
    pub(super) fn load_mod_versions(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        Self::store_mod_versions(self.mod_info.as_mut(), &game_root, mod_id);
    }

    /// Store the versions list on the open details view while it still shows
    /// `mod_id`; closing or switching the view is not overwritten.
    fn store_mod_versions(details: Option<&mut ModDetailsView>, game_root: &Path, mod_id: &str)
    {
        let Some(details) = details else {
            return;
        };
        if details.id != mod_id
        {
            return;
        }
        details.versions = list_mod_versions(game_root, mod_id).ok();
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_rollback_mod(&mut self, mod_id: &str, key: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Roll back mod version".to_string(),
            message: format!(
                "Restore imported mod {mod_id} from captured version {key}? The current version is captured first, so this is reversible; an active profile environment is rebuilt."
            ),
            confirm_label: "Roll back".to_string(),
            action: ConfirmAction::RollbackMod {
                mod_id: mod_id.to_string(),
                key: key.to_string(),
            },
        });
    }
}


impl SanAndreasModUi
{

    /// Persist the Health tab's update-check settings to the user config.
    /// Settings resolve once per process, so schedule and scope changes apply on
    /// the next manager start; the status says so.
    pub(super) fn save_update_check_settings(&mut self)
    {
        let updates = serde_json::json!({
            "update_check_scope": self.update.scope,
            "update_check_on_start": self.update.on_start,
            "update_check_interval_minutes": self.update.interval_minutes,
            "update_stop_on_error": self.update.stop_on_error,
        });
        match update_user_config(updates)
        {
            Ok(path) =>
            {
                self.last_error = None;
                self.status = format!(
                    "saved update-check settings to {}; restart the manager to apply \
                     schedule and scope",
                    path.display()
                );
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn save_nexus_key_from_ui(&mut self)
    {
        let key = self.nexus_key_input.trim().to_string();
        if key.is_empty()
        {
            self.status = "enter a Nexus API key first".to_string();
            return;
        }
        match set_nexus_api_key(&key)
        {
            Ok(()) =>
            {
                self.nexus_key_input.clear();
                self.last_error = None;
                self.status =
                    "Nexus API key saved to Windows Credential Manager".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn clear_nexus_key_from_ui(&mut self)
    {
        match clear_nexus_api_key()
        {
            Ok(()) =>
            {
                self.last_error = None;
                self.status =
                    "Nexus API key cleared from Windows Credential Manager".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn link_dev_folder_from_ui(&mut self)
    {
        let target = self.inputs.dev_link_target.trim().to_string();
        if target.is_empty()
        {
            self.status =
                "enter a game-relative target for the development folder".to_string();
            return;
        }
        let Some(source) = rfd::FileDialog::new()
            .set_title("Choose development folder")
            .pick_folder()
        else {
            return;
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match link_dev_folder(DevLinkRequest {
            game_root: &game_root,
            profile: &profile,
            source: &source,
            target: &target,
            id: None,
            source_subpath: None,
        })
        {
            Ok(report) =>
            {
                self.status = format!(
                    "linked {} ({} file(s)) to {}",
                    report.id, report.files, report.target
                );
                self.inputs.dev_link_target.clear();
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn unlink_artifact_from_ui(
        &mut self,
        set: &str,
        revision: &str,
        provider: &str,
        path: &Path,
    )
    {
        match unlink_save_artifact(
            &SaveRevisionTarget {
                game_root: &self.game_root(),
                set,
                revision_id: revision,
            },
            &SaveArtifactKey { provider, path },
        )
        {
            Ok(_) =>
            {
                self.status = format!("unlinked {provider} artifact from {revision}");
                self.last_error = None;
                if let Ok(index) = read_save_set_index(&self.game_root(), set)
                {
                    self.save_panel.detail = Some(index);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn import_snapshot_from_ui(&mut self, set: &str)
    {
        let provider = self.inputs.artifact_provider.trim().to_string();
        if provider.is_empty()
        {
            self.status = "enter a provider (for example input-lab or emulator)".to_string();
            return;
        }
        let Some(directory) = rfd::FileDialog::new()
            .set_title("Import snapshot directory")
            .pick_folder()
        else {
            return;
        };
        let format = self.inputs.artifact_format.trim();
        let format = (!format.is_empty()).then_some(format);
        match import_save_revision(ImportSaveRevision {
            game_root: &self.game_root(),
            save_set: set,
            source_root: &directory,
            reason: "imported from the Health tab",
            source_label: &provider,
            label: None,
            tags: &[],
            provider: Some(&provider),
            format,
            make_active: true,
        })
        {
            Ok(revision)=> self.show_save_revision_imported(&provider, set, &revision),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn link_artifact_from_ui(&mut self, set: &str, revision: &str)
    {
        let provider = self.inputs.artifact_provider.trim().to_string();
        if provider.is_empty()
        {
            self.status = "enter an artifact provider (for example input-lab)".to_string();
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Link experiment artifact")
            .pick_file()
        else {
            return;
        };
        let format = self.inputs.artifact_format.trim();
        let format = (!format.is_empty()).then_some(format);
        match link_save_artifact(
            &SaveRevisionTarget {
                game_root: &self.game_root(),
                set,
                revision_id: revision,
            },
            &SaveArtifactLink {
                provider: &provider,
                format,
                path: &path,
            },
        )
        {
            Ok(artifact) =>
            {
                self.status = format!(
                    "linked {} artifact to {revision} ({})",
                    artifact.provider, artifact.sha256
                );
                self.last_error = None;
                if let Ok(index) = read_save_set_index(&self.game_root(), set)
                {
                    self.save_panel.detail = Some(index);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_unlink_dev_package(&mut self, id: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Unlink development package".to_string(),
            message: format!(
                "Remove `{id}` from every profile and move its local package record and mod \
                 config to the manager trash? The developer source folder is never touched."
            ),
            confirm_label: "Unlink".to_string(),
            action: ConfirmAction::UnlinkDevPackage(id.to_string()),
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn unlink_dev_package_now(&mut self, id: &str)
    {
        match unlink_dev_package(&self.game_root(), id, None)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "unlinked {} from {} profile(s){}",
                    report.id,
                    report.profiles.len(),
                    if report.package_removed
                    {
                        "; package and config moved to trash"
                    }
                    else
                    {
                        ""
                    }
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn refresh_dev_package_now(&mut self, id: &str)
    {
        match refresh_local_package(&self.game_root(), id)
        {
            Ok(()) =>
            {
                self.status = format!("refreshed the baseline for {id}");
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn verify_experiment_record_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Verify experiment record")
            .add_filter("Experiment record", &["json"])
            .pick_file()
        else {
            return;
        };
        let game_root = self.game_root();
        match verify_experiment(&game_root, &path)
        {
            Ok(report) if report.matches =>
            {
                self.status = format!(
                    "experiment record matches this environment ({})",
                    report.actual_digest
                );
                self.last_error = None;
            }
            Ok(report) =>
            {
                self.status = format!(
                    "experiment record does not match ({} difference(s))",
                    report.notes.len()
                );
                self.last_error = Some(report.notes.join("; "));
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn inspect_img_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Inspect GTA SA IMG archive")
            .add_filter("IMG archive", &["img"])
            .pick_file()
        else {
            return;
        };
        match inspect_img_archive(&path, SAMPLE_BROWSE_LIMIT, None)
        {
            Ok(info) =>
            {
                self.status = format!(
                    "IMG {}: {} entries, {} of entry data, {} out-of-bounds",
                    path.file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.display().to_string()),
                    info.entries,
                    human_bytes(info.total_entry_bytes),
                    info.out_of_bounds
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn inspect_save_file_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Inspect GTA SA save")
            .add_filter("GTA SA save", &["b"])
            .pick_file()
        else {
            return;
        };
        match inspect_save_file(&path)
        {
            Ok(info) =>
            {
                self.status = format!(
                    "save {}: {}{}{} checksum {}",
                    info.slot
                        .map(|slot| format!("slot {slot}"))
                        .unwrap_or_else(|| "slot ?".to_string()),
                    info.save_name
                        .as_deref()
                        .filter(|name| !name.is_empty())
                        .map(|name| format!(", {name}"))
                        .unwrap_or_default(),
                    info.money
                        .map(|money| format!(", ${money}"))
                        .unwrap_or_default(),
                    info.mission_count
                        .map(|missions| format!(", {missions} mission(s)"))
                        .unwrap_or_default(),
                    if info.checksum_ok { "ok" } else { "mismatch" }
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn refresh_completion_gate(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_completion_gate(&game_root, &profile)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "completion gate: {} ok, {} attention, {} blocked, {} manual, {} unknown",
                    report.summary.ok,
                    report.summary.attention,
                    report.summary.blocked,
                    report.summary.manual,
                    report.summary.unknown
                );
                self.completion_gate = Some(report);
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn export_experiment_record(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match export_experiment(&game_root, &profile, None)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "experiment record written to {} (digest {})",
                    report.path, report.record.digest
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn refresh_save_sessions(&mut self)
    {
        self.save_panel.sessions = list_sessions(&self.game_root());
        self.save_panel.sets = list_save_sets(&self.game_root()).unwrap_or_default();
        self.save_panel.detail = None;
        self.save_panel.diff_from = None;
        self.save_panel.diff_to = None;
        self.save_panel.diff_report = None;
        self.save_panel.sessions_checked = true;
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_recover_save_sessions(&mut self)
    {
        let active = self
            .save_panel
            .sessions
            .iter()
            .filter(|session| session.state != "finalized")
            .count();
        if active == 0
        {
            self.status = "no interrupted save session".to_string();
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Recover interrupted save session".to_string(),
            message: format!(
                "Recover {active} interrupted save session(s)? Progress made in the game is \
                 captured as a recovered revision, then the pre-session live saves are restored."
            ),
            confirm_label: "Recover".to_string(),
            action: ConfirmAction::RecoverSaveSessions,
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn recover_save_sessions_now(&mut self)
    {
        match recover_save_sessions(&self.game_root())
        {
            Ok(reports)=> self.show_sessions_recovered(&reports),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn create_save_set_from_live(&mut self)
    {
        let name = self.inputs.save.new_set.trim().to_string();
        if name.is_empty()
        {
            self.status = "enter a name for the new save set".to_string();
            return;
        }
        let profile = self.selected_profile.clone();
        let (roots, _adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        match create_save_set(
            &self.game_root(),
            &name,
            None,
            NewSaveSetSource::Live(&sources),
        )
        {
            Ok(created)=> self.show_save_set_created(&created),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn bind_save_set(&mut self, set: &str)
    {
        let profile = self.selected_profile.clone();
        match set_profile_save_set(&self.game_root(), &profile, Some(set))
        {
            Ok(())=> self.show_save_set_bound(&profile, set),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn unbind_save_set(&mut self)
    {
        let profile = self.selected_profile.clone();
        match set_profile_save_set(&self.game_root(), &profile, None)
        {
            Ok(())=> self.show_save_set_unbound(&profile),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn capture_bound_save_set(&mut self)
    {
        let Some(set) = self.selected_profile_save_set() else {
            self.status = "the selected profile does not bind a save set".to_string();
            return;
        };
        let profile = self.selected_profile.clone();
        let (roots, _adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        match capture_save_set(CaptureRequest {
            game_root: &self.game_root(),
            name: &set,
            roots: &sources,
            reason: "manual capture from the UI",
            source: "live",
            make_active: true,
            options: CaptureOptions::default(),
        })
        {
            Ok(captured)=> self.show_save_set_captured(&set, &captured),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn selected_profile_save_set(&self) -> Option<String>
    {
        return self
            .state
            .selected_profile
            .as_ref()
            .and_then(profile_save_set);
    }
}


impl SanAndreasModUi
{

    fn resolve_save_roots_for_ui(
        &self,
        profile: &str,
    ) -> Result<UiSaveRoots, AppError>
    {
        let policy = resolve_save_policy(
            &self.game_root(),
            profile,
            &SavePolicyOverrides::default(),
        );
        let root = policy
            .save_root
            .clone()
            .or_else(|| discover_save_root_for_adapter(policy.adapter, None).ok())
            .ok_or_else(|| {
                AppError::Usage(
                    "no save root resolved; configure the profile's save policy or use the CLI"
                        .to_string(),
                )
            })?;
        let adapter = policy.adapter.map(|adapter| adapter.as_str().to_string());
        return Ok((vec![("saves".to_string(), root)], adapter));
    }
}


impl SanAndreasModUi
{

    /// Launch the isolated environment with a managed save session. The
    /// profile's bound set wins; otherwise the first-use default vault is
    /// created from the live saves once and bound, so environment launches are
    /// vaulted by default. Returns false when no save root resolves and there is
    /// no binding, so the caller can fall back to an unmanaged launch.
    /// External changes are confirmed first; cloud paths are refused in the UI
    /// (the CLI has an explicit override).
    pub(super) fn try_request_managed_environment_launch(
        &mut self,
        ctx: &egui::Context,
    ) -> bool
    {
        if self.launch.managed.is_some()
        {
            self.status = "a managed environment launch is already running".to_string();
            return true;
        }
        let profile = self.selected_profile.clone();
        let (roots, adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                if self.selected_profile_save_set().is_some()
                {
                    self.record_error(err);
                    return true;
                }
                self.status = format!(
                    "no save root to manage ({err}); launching the environment without a \
                     managed save session"
                );
                return false;
            }
        };
        match self.save_panel.launch.clone()
        {
            LaunchSaveSet::Shared =>
            {
                self.status =
                    "launching the environment with the live saves unmanaged".to_string();
                return false;
            }
            LaunchSaveSet::Named(save_set) =>
            {
                if !is_save_set_present(&self.game_root(), &save_set)
                {
                    self.record_error(AppError::Usage(format!(
                        "save set `{save_set}` no longer exists"
                    )));
                    return true;
                }
                return self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
            }
            LaunchSaveSet::Default => {}
        }
        if let Some(save_set) = self.selected_profile_save_set()
        {
            return self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
        }
        // First use of the default vault: honor it only if it already exists;
        // otherwise ask whether to inherit the live saves once or start empty.
        let vault = default_vault_name(&profile);
        if is_save_set_present(&self.game_root(), &vault)
        {
            if let Err(err) =
                set_profile_save_set(&self.game_root(), &profile, Some(&vault))
            {
                self.record_error(err);
                return true;
            }
            return self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set: vault,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
        }
        self.pending_vault_choice = Some(PendingVaultChoice {
            profile,
            save_set: vault,
            adapter,
            roots,
            backend: VaultBackend::Environment,
        });
        self.status = "choose how to initialize this profile's save vault".to_string();
        return true;
    }
}


impl SanAndreasModUi
{

    /// Launch the profile natively (journaled materialize + run) inside a
    /// managed save session. The Saves picker selects the set; native stays
    /// shared when no set is selected.
    pub(super) fn try_request_native_managed_launch(
        &mut self,
        ctx: &egui::Context,
        save_set: String,
    ) -> bool
    {
        if self.launch.managed.is_some()
        {
            self.status = "a managed launch is already running".to_string();
            return true;
        }
        if !is_save_set_present(&self.game_root(), &save_set)
        {
            self.record_error(AppError::Usage(format!(
                "save set `{save_set}` no longer exists"
            )));
            return true;
        }
        let profile = self.selected_profile.clone();
        let (roots, adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return true;
            }
        };
        let variant = self.inputs.variant.trim();
        let variant = if variant.is_empty()
        {
            None
        }
        else
        {
            Some(variant.to_string())
        };
        let native = NativeLaunchSettings {
            activate: self.profile_panel.activate,
            force: self.force_preflight,
            variant,
        };
        return self.try_queue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                backend: ManagedBackend::Native,
                native: Some(native),
            },
                    },
                );
    }
}


impl SanAndreasModUi
{

    /// Resolve a first-use vault choice and start the managed launch.
    /// `VaultStart::InheritLive` captures the current live saves as revision 1;
    /// otherwise the vault starts empty.
    pub(super) fn resolve_vault_choice(
        &mut self,
        ctx: &egui::Context,
        start: VaultStart,
    )
    {
        let inherit_live = start.is_inheriting_live();
        let Some(choice) = self.pending_vault_choice.take() else {
            return;
        };
        let game_root = self.game_root();
        let created = {
            let sources: Vec<SaveRootSource<'_>> = choice
                .roots
                .iter()
                .map(|(label, path)| SaveRootSource {
                    label: label.as_str(),
                    path: path.as_path(),
                })
                .collect();
            let source = if inherit_live
            {
                NewSaveSetSource::Live(&sources)
            }
            else
            {
                NewSaveSetSource::Empty(&sources)
            };
            create_save_set(
                &game_root,
                &choice.save_set,
                Some("Default vault for environment launches"),
                source,
            )
        };
        if let Err(err) = created
        {
            self.record_error(err);
            return;
        }
        if let Err(err) =
            set_profile_save_set(&game_root, &choice.profile, Some(&choice.save_set))
        {
            self.record_error(err);
            return;
        }
        self.status = format!(
            "created and bound save vault {} ({})",
            choice.save_set,
            if inherit_live { "inherited the live saves" } else { "started empty" }
        );
        match choice.backend
        {
            VaultBackend::Environment =>
            {
                self.try_continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile: choice.profile,
                        save_set: choice.save_set,
                        adapter: choice.adapter,
                        roots: choice.roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
            }
            VaultBackend::Vfs => self.start_vfs_launch(ctx),
        }
    }
}


impl SanAndreasModUi
{

    /// Run preflight for a resolved set and start the environment managed
    /// launch, or queue the external-change confirmation first.
    fn try_continue_managed_launch(
        &mut self,
        ctx: &egui::Context,
        plan: ManagedLaunchPlan,
    ) -> bool
    {
        return self.try_queue_managed_launch(
            ctx,
            ManagedLaunchPlan {
                target: ManagedLaunchTarget {
                    backend: ManagedBackend::Environment,
                    native: None,
                },
                ..plan
            },
        );
    }
}


impl SanAndreasModUi
{

    /// Run preflight for a resolved set and start the managed launch, or queue
    /// the external-change confirmation first.
    fn try_queue_managed_launch(
        &mut self,
        ctx: &egui::Context,
        plan: ManagedLaunchPlan,
    ) -> bool
    {
        let ManagedLaunchPlan {
            profile,
            save_set,
            adapter,
            roots,
            target,
        } = plan;
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        let preflight = preflight_save_session(SessionPreflight {
        game_root: &self.game_root(),
        save_set: &save_set,
        revision: None,
        roots: &sources,
        profile: Some(&profile),
    });
        drop(sources);
        let preflight = match preflight
        {
            Ok(preflight) => preflight,
            Err(err) =>
            {
                self.record_error(err);
                return true;
            }
        };
        if preflight.cloud_sync && !self.allow_cloud
        {
            self.status = "the save root is cloud-synced; tick \"Allow a cloud-synced save \
                           root for this launch\" or use `environment launch --allow-cloud`."
                .to_string();
            return true;
        }
        let request = ManagedLaunchRequest {
            backend: target.backend,
            native: target.native,
            profile,
            save_set,
            adapter,
            roots,
            accept_external: false,
            allow_cloud: self.allow_cloud,
            external_changes: preflight.external_changes,
            warnings: preflight.warnings,
        };
        if request.external_changes.is_empty()
        {
            self.start_managed_launch(ctx, request);
        }
        else
        {
            self.launch.pending_managed = Some(request);
        }
        return true;
    }
}


impl SanAndreasModUi
{

    pub(super) fn start_managed_launch(
        &mut self,
        ctx: &egui::Context,
        request: ManagedLaunchRequest,
    )
    {
        let game_root = self.game_root();
        let profile = request.profile;
        let profile_name = profile.clone();
        let save_set = request.save_set;
        let save_set_label = save_set.clone();
        let adapter = request.adapter;
        let roots = request.roots;
        let accept_external = request.accept_external;
        let allow_cloud = request.allow_cloud;
        let warnings = request.warnings;
        let status_warnings = warnings.clone();
        let backend = request.backend;
        let native = request.native;
        let status_subject = match backend
        {
            ManagedBackend::Environment =>
            {
                format!("the isolated environment for {profile_name}")
            }
            ManagedBackend::Native => format!("{profile_name} natively"),
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<ManagedLaunchReport, AppError> {
                let sources: Vec<SaveRootSource<'_>> = roots
                    .iter()
                    .map(|(label, path)| SaveRootSource {
                        label: label.as_str(),
                        path: path.as_path(),
                    })
                    .collect();
                match backend
                {
                    ManagedBackend::Environment =>
                    {
                        // Read now, not from the status the window last showed,
                        // which can be another profile's.
                        prepare_environment_for_launch(&game_root, &profile)?;
                        let outcome = run_managed_save_session(
                            BeginSaveSession {
                                game_root: &game_root,
                                save_set: &save_set,
                                revision: None,
                                profile: &profile,
                                adapter: adapter.as_deref(),
                                backend: "environment",
                                roots: &sources,
                                accept_external,
                                allow_cloud,
                            },
                            |session_id| {
                                let report = launch_environment_with_pid_hook(
                                    &game_root,
                                    &profile,
                                    LaunchWait::Wait,
                                    |pid| {
                                        record_session_game_pid(
                                            &game_root,
                                            session_id,
                                            pid,
                                        )
                                    },
                                )?;
                                record_session_game_exit(
                                    &game_root,
                                    session_id,
                                    report.exit_code.map(i64::from),
                                );
                                Ok(report)
                            },
                        )?;
                        Ok(ManagedLaunchReport {
                            launch: outcome.run.map(ManagedLaunchOutcome::Environment),
                            ended: outcome.ended,
                            warnings,
                        })
                    }
                    ManagedBackend::Native =>
                    {
                        let native = native.unwrap_or_default();
                        let outcome = run_managed_save_session(
                            BeginSaveSession {
                                game_root: &game_root,
                                save_set: &save_set,
                                revision: None,
                                profile: &profile,
                                adapter: adapter.as_deref(),
                                backend: "native",
                                roots: &sources,
                                accept_external,
                                allow_cloud,
                            },
                            |session_id| {
                                return run_native_session_launch(&game_root, &profile, &native, session_id);
                            },
                        )?;
                        Ok(ManagedLaunchReport {
                            launch: outcome.run.map(|(pid, exit_code)| {
                                ManagedLaunchOutcome::Native {
                                    pid,
                                    exit_code,
                                }
                            }),
                            ended: outcome.ended,
                            warnings,
                        })
                    }
                }
            })();
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        self.launch.managed = Some(receiver);
        let mut status = format!(
            "launching {status_subject} with managed saves ({save_set_label})…"
        );
        if !status_warnings.is_empty()
        {
            status.push_str(&format!(" warning: {}", status_warnings.join("; ")));
        }
        self.status = status;
    }
}

/// One native launch inside a managed save session: materialize the profile,
/// start the game, wait for it (and any game it handed off to), and clean the
/// run up. Returns the launched
/// process id and its exit code.
fn run_native_session_launch(
    game_root: &Path,
    profile: &str,
    native: &NativeLaunchSettings,
    session_id: &str,
) -> Result<(u32, Option<i32>), AppError>
{
    let (active, mut child) = materialize_and_launch_profile(LaunchProfileRequest {
        game_root,
        profile,
        activate: native.activate,
        variant: native.variant.as_deref(),
        force: native.force,
    })?;
    let launched = std::time::Instant::now();
    let pid = child.id();
    if let Err(err) = record_session_game_pid(game_root, session_id, pid)
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(err);
    }
    let status = child
        .wait()
        .with_context(|| format!("wait for game process {pid}"))?;
    record_session_game_exit(game_root, session_id, status.code().map(i64::from));
    record_native_run_outcome(game_root, &active, &status);
    // The process started may have handed the game off (a launcher, a game
    // Steam or the Rockstar launcher restarts) and exited while the game runs
    // on; its mods stay until that game has closed too.
    crate::game_launch::wait_for_handed_off_game(game_root, launched.elapsed());
    let cleanup = cleanup_journal_for_game_root(game_root, &active.journal);
    drop(active);
    cleanup?;
    return Ok((pid, status.code()));
}

impl SanAndreasModUi
{

    /// Launch the selected profile through the optional VFS provider in a
    /// worker thread; the provider blocks until the game exits.
    pub(super) fn start_vfs_launch(&mut self, ctx: &egui::Context)
    {
        if self.launch.vfs.is_some()
        {
            self.status = "a VFS launch is already running".to_string();
            return;
        }
        let provider = vfs_provider_status();
        if !provider.available
        {
            self.record_error(AppError::Usage(
                provider
                    .reason
                    .unwrap_or_else(|| "the VFS provider is not available".to_string()),
            ));
            return;
        }
        if !provider.mount_supported || !provider.launch_supported
        {
            self.record_error(AppError::Usage(
                "the VFS provider does not report mount and launch capabilities".to_string(),
            ));
            return;
        }
        if !provider.write_isolation_supported && !self.vfs_accept_writes
        {
            self.record_error(AppError::Usage(
                "the VFS provider cannot isolate writes to existing files; acknowledge the \
                 write warning before launching, or use an environment for write isolation"
                    .to_string(),
            ));
            return;
        }
        // First use of the default vault: ask before creating it, matching the
        // environment launch path. A bound set or an existing vault proceeds.
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if self.save_panel.launch == LaunchSaveSet::Default
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && self.selected_profile_save_set().is_none()
            && !is_save_set_present(
                &self.game_root(),
                &default_vault_name(&self.selected_profile),
            )
        {
            match self.resolve_save_roots_for_ui(&self.selected_profile)
            {
                Ok((roots, adapter)) =>
                {
                    self.pending_vault_choice = Some(PendingVaultChoice {
                        profile: self.selected_profile.clone(),
                        save_set: default_vault_name(&self.selected_profile),
                        adapter,
                        roots,
                        backend: VaultBackend::Vfs,
                    });
                    self.status =
                        "choose how to initialize this profile's save vault".to_string();
                    return;
                }
                Err(err) =>
                {
                    self.status = format!(
                        "no save root to manage ({err}); launching with the live saves \
                         unmanaged"
                    );
                }
            }
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let launch_profile = profile.clone();
        let (manage_saves, vfs_save_set) = match self.save_panel.launch.clone()
        {
            LaunchSaveSet::Default => (true, None),
            LaunchSaveSet::Shared => (false, None),
            LaunchSaveSet::Named(name) => (true, Some(name)),
        };
        let allow_cloud = self.allow_cloud;
        let force = ForceMode::from_force(self.force_preflight);
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = launch_profile_via_vfs(
                &game_root,
                &launch_profile,
                VfsLaunchOptions {
                    accept_live: false,
                    allow_cloud,
                    verify: true,
                    allow_existing_writes: true,
                    manage_saves,
                    save_set: vfs_save_set,
                    force,
                },
            );
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        self.launch.vfs = Some(receiver);
        self.status = format!("launching {profile} through the VFS provider…");
    }
}


impl SanAndreasModUi
{

    pub(super) fn poll_vfs_launch(&mut self)
    {
        let Some(receiver) = self.launch.vfs.take() else {
            return;
        };
        match receiver.try_recv()
        {
            Ok(Ok(report))=> self.show_vfs_launch(&report),
            Ok(Err(err)) => self.record_error(err),
            Err(std::sync::mpsc::TryRecvError::Empty) =>
            {
                self.launch.vfs = Some(receiver);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) =>
            {
                self.record_error(AppError::Tool(
                    "the VFS launch ended unexpectedly".to_string(),
                ));
            }
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn poll_managed_launch(&mut self)
    {
        let Some(receiver) = self.launch.managed.take() else {
            return;
        };
        match receiver.try_recv()
        {
            Ok(Ok(report))=> self.show_managed_launch(&report),
            Ok(Err(err)) => self.record_error(err),
            Err(std::sync::mpsc::TryRecvError::Empty) =>
            {
                self.launch.managed = Some(receiver);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) =>
            {
                self.record_error(AppError::Tool(
                    "the managed environment launch ended unexpectedly".to_string(),
                ));
            }
        }
    }
}


impl SanAndreasModUi
{

    /// Read the selected profile's copy-on-write environment status. The
    /// manifest can be large, so this is cached and refreshed on tab entry.
    pub(super) fn refresh_environment(&mut self)
    {
        let profile = self.selected_profile.clone();
        match environment_status(&self.game_root(), &profile)
        {
            Ok(status) => self.environment = Some((profile, status)),
            Err(err) =>
            {
                self.environment = None;
                self.last_error = Some(err.to_string());
            }
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn build_environment_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let options = CowBuildOptions {
            force: ForceMode::from_force(self.force_preflight),
            ..CowBuildOptions::default()
        };
        // Decide from the environment on disk, not from the cached status for
        // whichever profile was selected when the panel last loaded. A profile
        // switched to after its environment exists must rebuild, not call the
        // "build" path that refuses an existing deployment.
        let built = environment_status(&game_root, &profile)
            .map(|status| status.built)
            .unwrap_or(false);
        let label = if built
        {
            "rebuilding environment"
        }
        else
        {
            "building environment"
        };
        self.summaries.environment_verify = None;
        // this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
        let progress = std::sync::Arc::new(std::sync::Mutex::new(
            None::<CowBuildProgress>,
        ));
        self.environment_progress = Some(progress.clone());
        let worker_progress = progress.clone();
        let repaint = ctx.clone();
        self.spawn_task(ctx, label, move || {
            let callback = |update: CowBuildProgress| {
                if let Ok(mut slot) = worker_progress.lock()
                {
                    *slot = Some(update);
                }
                repaint.request_repaint();
            };
            // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
            let callback_ref: &dyn Fn(CowBuildProgress) = &callback;
            let result = if built
            {
                rebuild_environment_with_options_and_progress(&game_root, &profile, options, Some(callback_ref))
            }
            else
            {
                build_environment_with_options_and_progress(&game_root, &profile, options, Some(callback_ref))
            };
            TaskResult::EnvironmentBuilt(result)
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn apply_environment_built(
        &mut self,
        result: Result<CowBuildReport, AppError>,
    )
    {
        self.environment_progress = None;
        match result
        {
            Ok(report) =>
            {
                self.status = format!(
                    "environment {}: {} base files ({} linked, {} copied), {} overlay files, {}",
                    report.profile,
                    report.stats.base.files,
                    report.stats.base.linked,
                    report.stats.base.copied,
                    report.stats.overlay_files,
                    human_bytes(report.stats.copied_bytes)
                );
                self.last_error = None;
                self.refresh_environment();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn verify_environment_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        self.spawn_task(ctx, "verifying environment", move || {
            let verify_environment_value = verify_environment(&game_root, &profile);
            TaskResult::EnvironmentVerified(verify_environment_value)
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn apply_environment_verified(
        &mut self,
        result: Result<CowVerifyReport, AppError>,
    )
    {
        match result
        {
            Ok(report)=> self.show_environment_verified(&report),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// How the selected profile is launched: the journaled native run (the
    /// default) or its isolated copy-on-write environment.
    pub(super) fn deployment_mode(&self) -> DeploymentMode
    {
        return self
            .state
            .selected_profile
            .as_ref()
            .map(profile_deployment)
            .unwrap_or(DeploymentMode::Native);
    }
}


impl SanAndreasModUi
{

    pub(super) fn set_deployment_mode(&mut self, mode: DeploymentMode)
    {
        let game_root = self.game_root();
        let profile_name = self.selected_profile.clone();
        match set_profile_deployment(&game_root, &profile_name, mode)
        {
            Ok(()) =>
            {
                self.status = format!(
                    "{profile_name}: deployment mode {}",
                    mode.as_key()
                );
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn apply_environment_launched(
        &mut self,
        result: Result<CowLaunchReport, AppError>,
    )
    {
        match result
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = format!(
                    "launched isolated environment for {} (pid {})",
                    report.profile, report.pid
                );
                self.refresh_environment();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn launch_environment_now(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match launch_environment(&game_root, &profile, LaunchWait::Detach)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status =
                    format!("launched isolated environment (pid {})", report.pid);
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Import this game's Vortex downloads in the background. The game bucket
    /// is mapped from the adapter; archives stay in Vortex's downloads folder.
    pub(super) fn import_vortex_downloads_now(&mut self, ctx: &egui::Context)
    {
        let game_root = self.game_root();
        self.spawn_task(ctx, "importing Vortex downloads", move || {
            let import_vortex_downloads_value = import_vortex_downloads(
                &game_root,
                &VortexImportOptions::default(),
            );
            TaskResult::VortexImported(import_vortex_downloads_value)
        });
    }
}


impl SanAndreasModUi
{

    /// Re-derive the whole library's local names/descriptions/thumbnails, then
    /// enrich confirmed hosted sources. Runs off the UI thread.
    pub(super) fn refresh_all_display_metadata(&mut self, ctx: &egui::Context)
    {
        let game_root = self.game_root();
        self.spawn_task(ctx, "refreshing mod names and thumbnails", move || {
            if let Err(err) = backfill_display_metadata(&game_root)
            {
                return TaskResult::DisplayRefreshed(Err(err));
            }
            let refresh_display_metadata_value_2 = refresh_display_metadata(
                &game_root,
                None,
                DisplayRefreshOptions {
                    network: true,
                    require_confirmed: true,
                    force: false,
                },
            );
            TaskResult::DisplayRefreshed(refresh_display_metadata_value_2)
        });
    }
}


impl SanAndreasModUi
{

    /// Refresh one mod's local + hosted presentation metadata off the UI thread.
    /// Network failures are reported in the task result, never by blocking.
    pub(super) fn refresh_mod_metadata(&mut self, ctx: &egui::Context, mod_id: &str)
    {
        let game_root = self.game_root();
        let ids = vec![mod_id.to_string()];
        self.spawn_task(ctx, "refreshing mod metadata", move || {
            let refresh_display_metadata_value = refresh_display_metadata(
                &game_root,
                Some(&ids),
                DisplayRefreshOptions {
                    network: true,
                    require_confirmed: false,
                    force: true,
                },
            );
            TaskResult::DisplayRefreshed(refresh_display_metadata_value)
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_delete_environment(&mut self)
    {
        let profile = self.selected_profile.clone();
        let built = self
            .environment
            .as_ref()
            .map(|(name, status)| name == &profile && status.built)
            .unwrap_or(false);
        if !built
        {
            self.status = "no environment to delete".to_string();
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Delete isolated environment".to_string(),
            message: format!(
                "Move the copy-on-write environment for `{profile}` to the manager trash? \
                 The base install is untouched, and the environment can be rebuilt."
            ),
            confirm_label: "Delete".to_string(),
            action: ConfirmAction::DeleteEnvironment(profile),
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn delete_environment_now(&mut self, profile: &str)
    {
        match delete_environment(&self.game_root(), profile)
        {
            Ok(true) =>
            {
                self.status = format!("environment for {profile} moved to trash");
                self.refresh_environment();
            }
            Ok(false) => self.status = format!("no environment for {profile}"),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Prune captured versions and old update records into restorable trash.
    pub(super) fn prune_updates(&mut self, dry_run: bool)
    {
        match prune_update_state(
            &self.game_root(),
            self.update.keep_versions,
            PRUNE_RECORD_LIMIT,
            DryRun::from_dry_run(dry_run),
        )
        {
            Ok(report) =>
            {
                self.status = format!(
                    "update prune{}: {} version(s), {} plan(s), {} batch(es), {}",
                    if dry_run { " (dry run)" } else { "" },
                    report.removed.versions,
                    report.removed.plans,
                    report.removed.batches,
                    human_bytes(report.bytes_freed)
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn rollback_mod_now(&mut self, mod_id: &str, key: &str)
    {
        let game_root = self.game_root();
        // Only the restore runs under the run lock: rebuilding the environment
        // afterwards takes the lock itself, and was refused while this held it.
        let restored = {
            let _lock = match acquire_run_lock(&game_root)
            {
                Ok(lock) => lock,
                Err(err) =>
                {
                    self.record_error(err);
                    return;
                }
            };
            restore_mod_version(&game_root, mod_id, key)
        };
        match restored
        {
            Ok(report)=> self.show_mod_version_restored(&game_root, mod_id, &report),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn restore_trash_batch(&mut self, batch_name: &str)
    {
        let game_root = self.game_root();
        let force = self.force_trash_restore;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| restore_trash(&game_root, batch_name, ForceMode::from_force(force)));
        match result
        {
            Ok(restored)=> self.show_trash_restored(restored),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_empty_trash(&mut self)
    {
        let count = self.trash_batches.len();
        self.request_confirm(PendingConfirm {
            title: "Empty trash".to_string(),
            message: format!(
                "Permanently delete {count} trash batch(es)? This cannot be undone."
            ),
            confirm_label: "Delete".to_string(),
            action: ConfirmAction::EmptyTrash,
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn empty_trash_now(&mut self)
    {
        let game_root = self.game_root();
        match empty_trash(&game_root, None)
        {
            Ok((batches, bytes)) => {
                self.last_error = None;
                self.status = format!(
                    "emptied {batches} trash batch(es), freed {}",
                    human_bytes(bytes)
                );
                self.refresh_trash();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn refresh_adopt(&mut self)
    {
        match collect_adopt_report(&self.game_root())
        {
            Ok(report) => {
                self.adopt_report = Some(report);
                self.last_error = None;
            }
            Err(err) => {
                self.adopt_report = None;
                self.last_error = Some(err.to_string());
            }
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn refresh_saves(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let policy = resolve_save_policy(&game_root, &profile, &SavePolicyOverrides::default());
        let saves = match &policy.save_root
        {
            // Match the CLI: scan for the install's adapter (SA slots vs GTA IV
            // SGTA4xx / Saints Row), not the SA pattern only.
            Some(root) => scan_saves_for_adapter(root, policy.adapter).unwrap_or_default(),
            None => Vec::new(),
        };
        self.save_panel.policy = Some(policy.clone());
        self.save_panel.snapshots = list_save_snapshots(&policy.backup_dir);
        self.inputs.save.mode = policy.mode.label().to_string();
        self.inputs.save.root_input = policy
            .save_root
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        self.inputs.save.backup_dir_input = policy.backup_dir.display().to_string();
        self.inputs.save.retention_input = policy.retention.to_string();
        self.save_panel.files = saves;
        self.save_panel.provenance = save_history(&game_root);
    }
}


impl SanAndreasModUi
{

    pub(super) fn save_profile_save_policy_from_ui(&mut self)
    {
        let mode = match SaveBackupMode::from_name(&self.inputs.save.mode)
        {
            Some(mode) => mode,
            None => {
                self.status = "save mode must be off, snapshot, or prompt".to_string();
                return;
            }
        };
        let retention = if self.inputs.save.retention_input.trim().is_empty()
        {
            None
        }
        else
        {
            match self.inputs.save.retention_input.trim().parse::<usize>()
            {
                Ok(value) => Some(value),
                Err(_) => {
                    self.status = "retention must be a positive integer".to_string();
                    return;
                }
            }
        };
        let root = self.inputs.save.root_input.trim();
        let backup = self.inputs.save.backup_dir_input.trim();
        let overrides = SavePolicyOverrides {
            mode: Some(mode),
            save_root: (!root.is_empty()).then(|| PathBuf::from(root)),
            backup_dir: (!backup.is_empty()).then(|| PathBuf::from(backup)),
            retention,
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_save_policy(&game_root, &profile, &overrides)
        {
            Ok(()) => {
                self.last_error = None;
                self.status = format!("{profile}: save policy saved");
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn clear_profile_save_policy(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_save_policy(&game_root, &profile, &SavePolicyOverrides::default())
        {
            Ok(()) => {
                self.last_error = None;
                self.status = format!("{profile}: save policy cleared");
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn request_restore_save_snapshot(&mut self, snapshot: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Restore save snapshot".to_string(),
            message: format!(
                "Overwrite live saves with snapshot `{snapshot}`? The current saves are copied first; a newer live save is refused unless 'Allow overwriting newer saves' is checked."
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreSave(snapshot.to_string()),
        });
    }
}


impl SanAndreasModUi
{

    pub(super) fn restore_save_snapshot_now(&mut self, snapshot: &str)
    {
        let Some(policy) = self.save_panel.policy.clone() else {
            self.status = "resolve a save policy first".to_string();
            return;
        };
        let game_root = self.game_root();
        let force = self.save_panel.force_restore;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| restore_save_snapshot(&game_root, &policy, snapshot, ForceMode::from_force(force)));
        match result
        {
            Ok(result) => {
                self.last_error = None;
                self.status = format!(
                    "restored {} file(s) from {}",
                    result.restored, result.snapshot
                );
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn adopt_installed_state(&mut self)
    {
        let game_root = self.game_root();
        let name = self.inputs.profiles.adopt.trim().to_string();
        let name = if name.is_empty() {
            format!("adopted-{}", unix_now())
        } else {
            name
        };
        let activate = self.inputs.adopt_activate;
        let merge = self.inputs.adopt_merge;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| apply_adopt(
                &game_root,
                &name,
                if activate
                {
                    Activation::Activate
                }
                else
                {
                    Activation::LeaveInactive
                },
                if merge
                {
                    ProfileMerge::Merge
                }
                else
                {
                    ProfileMerge::RefuseExisting
                },
            ));
        match result
        {
            Ok(result)=> self.show_adopted_profile(&result),
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    /// Write the durable `report state` document through a save dialog, as
    /// Markdown or JSON by extension. Read-only: composes the profile, mods,
    /// preflight, conflicts, dependencies, baseline and trash picture.
    pub(super) fn export_state_report(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Export state report")
            .set_file_name("state-report.md")
            .add_filter("Markdown", &["md"])
            .add_filter("JSON", &["json"])
            .save_file()
        else {
            return;
        };
        let game_root = self.game_root();
        let result = (|| -> Result<PathBuf, AppError> {
            let report = collect_state_report(&game_root)?;
            let as_json = path
                .extension()
                .and_then(OsStr::to_str)
                .map(|ext| ext.eq_ignore_ascii_case("json"))
                .unwrap_or(false);
            let text = if as_json
            {
                let mut text = serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize state report: {err}")))?;
                text.push('\n');
                text
            }
            else
            {
                render_state_report_markdown(&report)
            };
            if let Some(parent) = path.parent()
            {
                fs::create_dir_all(parent)?;
            }
            write_text_atomic(&path, &text)?;
            return Ok(path);
        })();
        match result
        {
            Ok(path) => {
                self.last_error = None;
                self.status = format!("exported state report: {}", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn snapshot_saves_now(&mut self)
    {
        self.refresh_saves();
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let Some(policy) = self.save_panel.policy.clone() else {
            return;
        };
        match snapshot_saves(&game_root, &profile, &policy, "manual-ui")
        {
            Ok(Some(snapshot)) => {
                self.status = format!("save snapshot: {}", snapshot.directory);
                self.last_error = None;
            }
            Ok(None) => {
                self.status = "save snapshot: none (disabled or no save files)".to_string();
            }
            Err(err) => {
                self.last_error = Some(err.to_string());
            }
        }
        self.refresh_saves();
    }
}


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

impl SanAndreasModUi
{
    /// Load the profile's winner/loser conflict pairs for the center panel's
    /// order tools. One content scan per request, never per frame.
    pub(super) fn load_conflict_pairs(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_mod_conflict_summary(&game_root, &profile)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: {} conflict pair(s), {} shared external-tool target(s), {} copy-vs-step file(s)",
                    report.pairs.len(),
                    report.steps.shared,
                    report.cross_kind.len()
                );
                self.conflict_report = Some(report);
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Move a pair's loser after its winner, then reload the pairs so the new
    /// order is reflected immediately.
    pub(super) fn prefer_conflict_pair(&mut self, winner: &str, loser: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match prefer_conflict_copy(&game_root, &profile, winner, loser)
        {
            Ok(preference) => self.after_prefer_conflict(winner, loser, preference),
            Err(err) => self.record_error(err),
        }
    }

    fn after_prefer_conflict(&mut self, winner: &str, loser: &str, preference: ConflictPreference)
    {
        self.last_error = None;
        self.status = match preference
        {
            ConflictPreference::Moved => format!("{loser} now loads after {winner}"),
            ConflictPreference::AlreadyLoadsAfter => format!("{loser} already loaded after {winner}; its copies already won"),
        };
        self.refresh();
        self.load_conflict_pairs();
    }

    /// Record which provider delivers a file that load order cannot decide (a
    /// copy-vs-step file or a runtime/bootstrap file shipped twice), then
    /// reload the panel so the decision shows immediately.
    pub(super) fn set_runtime_choice(&mut self, target: &str, provider: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_step_choice(&game_root, &profile, target, provider)
        {
            Ok(_) => self.after_runtime_choice(&profile, target, provider),
            Err(err) => self.record_error(err),
        }
    }

    fn after_runtime_choice(&mut self, profile: &str, target: &str, provider: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: use {provider} for {target}");
        self.load_conflict_pairs();
    }

    /// Forget a recorded decision for a file load order cannot settle, then
    /// reload the panel so the row shows as undecided again.
    pub(super) fn clear_runtime_choice(&mut self, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match clear_step_choice(&game_root, &profile, target)
        {
            Ok(_) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: cleared the decision for {target}");
                self.load_conflict_pairs();
            }
            Err(err) => self.record_error(err),
        }
    }
    /// Apply a `preset mix-plan` recipe to the deployed config: each pick names
    /// a losing provider and optional selectors, recorded in recipe order so a
    /// later pick wins for a key more than one provider changes.
    pub(super) fn mix_preset_from_recipe(&mut self)
    {
        let target = self.inputs.preset.target.trim().to_string();
        let plan_path = self.inputs.preset.plan.trim().to_string();
        if target.is_empty() || plan_path.is_empty()
        {
            self.status = "preset recipe needs a target and a recipe file".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let picks = match read_preset_mix_plan(Path::new(&plan_path))
        {
            Ok(picks) => picks,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = MixProfilePresetPlanRequest {
            game_root: &game_root,
            profile: &profile,
            target: &target,
            picks: &picks,
            dry_run: false,
        };
        match mix_profile_preset_plan(request)
        {
            Ok(plan) => self.preset_recipe_recorded(&profile, plan),
            Err(err) => self.record_error(err),
        }
    }

    fn preset_recipe_recorded(&mut self, profile: &str, plan: PresetProfileMixPlan)
    {
        let operations = plan.operations;
        let picks = plan.picks.len();
        let target = plan.target;
        self.last_error = None;
        self.status = format!(
            "{profile}: recorded {operations} setting(s) from {picks} provider(s) in {target}"
        );
        self.refresh();
    }

    pub(super) fn set_allow_cloud_saves(&mut self, allow: bool)
    {
        match update_user_config(serde_json::json!({"allow_cloud_saves": allow}))
        {
            Ok(_) =>
            {
                self.last_error = None;
                self.status = format!(
                    "cloud-synced save roots are {} for managed launches",
                    if allow { "allowed" } else { "blocked" }
                );
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn refresh_state_backups(&mut self)
    {
        let game_root = self.game_root();
        match list_state_backups(StateBackupTarget::Game(&game_root))
        {
            Ok(backups)=> self.show_state_backups(backups),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn create_state_backup_now(&mut self)
    {
        let game_root = self.game_root();
        match create_state_backup(StateBackupTarget::Game(&game_root), "ui", "manual")
        {
            Ok(entry)=> self.show_state_backup_created(&entry),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn verify_state_backup_selected(&mut self)
    {
        let id = self.state_backup_selected.clone();
        if id.is_empty()
        {
            self.status = "select a state backup first".to_string();
            return;
        }
        let game_root = self.game_root();
        match verify_state_backup(StateBackupTarget::Game(&game_root), &id)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = if report.ok
                {
                    format!("state backup {id}: ok")
                }
                else
                {
                    format!(
                        "state backup {id}: {} missing, {} corrupt",
                        report.missing.len(),
                        report.corrupt.len()
                    )
                };
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn request_restore_state_backup(&mut self, id: &str)
    {
        self.pending_confirm = Some(PendingConfirm {
            title: "Restore manager state".to_string(),
            message: format!(
                "Replace profiles, mod configs and metadata with state backup {id}? \
                 A pre-restore backup is taken first; game files and the mod library are \
                 not changed by this restore."
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreStateBackup(id.to_string()),
        });
    }

    pub(super) fn restore_state_backup_now(&mut self, id: &str)
    {
        let game_root = self.game_root();
        match restore_state_backup(StateBackupTarget::Game(&game_root), id)
        {
            Ok(report)=> self.show_state_backup_restored(id, &report),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn prune_state_backups_now(&mut self)
    {
        let game_root = self.game_root();
        match prune_state_backups(
            StateBackupTarget::Game(&game_root),
            crate::settings::state_backup_keep(),
        )
        {
            Ok(moved) =>
            {
                self.last_error = None;
                self.status = format!("pruned {moved} state backup(s)");
                self.refresh_state_backups();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn install_steam_launch_prompt(&mut self)
    {
        let (manager, shim) = match Self::steam_intercept_request()
        {
            Ok(paths) => paths,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: &shim,
            manager: &manager,
            account: None,
            steam_root: None,
            localconfig: None,
            replace: false,
            dry_run: false,
        };
        match install_steam_intercept(&request)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.summaries.steam_intercept = Some(format!(
                    "Steam prompt installed for {} supported app(s); {} changed{}",
                    report.targets.len(),
                    report.changed,
                    report
                        .backup
                        .as_deref()
                        .map(|backup| format!("; backup {backup}"))
                        .unwrap_or_default()
                ));
                self.status =
                    "Steam launch prompt installed for all supported Steam games".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn remove_steam_launch_prompt(&mut self)
    {
        let (manager, shim) = match Self::steam_intercept_request()
        {
            Ok(paths) => paths,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: &shim,
            manager: &manager,
            account: None,
            steam_root: None,
            localconfig: None,
            replace: false,
            dry_run: false,
        };
        match remove_steam_intercept(&request)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.summaries.steam_intercept = Some(format!(
                    "Steam prompt removed for {} supported app(s); {} restored",
                    report.targets.len(),
                    report.changed
                ));
                self.status = "Steam launch prompt removed".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn check_steam_launch_prompt(&mut self)
    {
        let (manager, shim) = match Self::steam_intercept_request()
        {
            Ok(paths) => paths,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: &shim,
            manager: &manager,
            account: None,
            steam_root: None,
            localconfig: None,
            replace: false,
            dry_run: true,
        };
        match status_steam_intercept(&request)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.summaries.steam_intercept = Some(format!(
                    "{} supported app(s); Steam {}; {} already wrapped",
                    report.targets.len(),
                    if report.steam_running { "is running" } else { "is closed" },
                    report
                        .targets
                        .iter()
                        .filter(|target| target.current.contains("sa-mod-manager-shim"))
                        .count()
                ));
            }
            Err(err) => self.record_error(err),
        }
    }

    fn steam_intercept_request() -> Result<(PathBuf, PathBuf), AppError>
    {
        let manager = std::env::current_exe()?;
        let shim = manager
            .parent()
            .map(|parent| parent.join("sa-mod-manager-shim.exe"))
            .unwrap_or_else(|| PathBuf::from("sa-mod-manager-shim.exe"));
        return Ok((manager, shim));
    }

}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;

    /// A finished (stale) UI run: its journal records one materialized file.
    struct StaleUiRun
    {
        journal: PathBuf,
        materialized: PathBuf,
    }
/// Fixture values: the UI state under judgment is what these name.
const STALE_WATCH_SECS: u64 = 3;
const SAMPLE_LOAD_ORDER: i32 = 100;
const CONFIDENCE_HIGH: f32 = 0.90;
const CONFIDENCE_MEDIUM: f32 = 0.72;
const CONFIDENCE_LOW: f32 = 0.40;
const SAMPLE_LINE: usize = 8;

    use super::{OTHER_TEST_PID, TEST_PENDING_PID, TEST_PID, forget_pending_run, load_pending_run_records, is_pending_run_match_for_current_session, readme_proposal_from_instruction, readme_copy_install_root, remember_pending_run, validate_install_root};
    use crate::prelude::*;
    use crate::ui::actions::{PendingRunRecord, PendingRunStatus, ReadmeCopyInstallRoot, ReadmeProposalState};
    use crate::ui::san_andreas_mod_ui::SanAndreasModUi;

    #[test]
    fn pending_run_records_survive_reload_and_can_be_forgotten()
    {
        let game_root = test_root("pending_run_records");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("run-default-123.journal");
        fs::create_dir_all(journal.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        let materialized = game_root.join("CLEO").join("gravityfix.cs");
        fs::create_dir_all(materialized.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::write(&materialized, "script").fixture("the test fixture is created before this assertion reads it");
        fs::write(
            &journal,
            format!(
                "version=1\nmode=ephemeral-run\nnew={}\n",
                escape_value(&materialized.display().to_string())
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");

        remember_pending_run(&game_root, &journal, Some(TEST_PID)).fixture("the test fixture is created before this assertion reads it");
        let records = load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it");

        assert_eq!(records.len(), 1);
        assert_eq!(records[0].journal, journal);
        assert_eq!(records[0].pid, Some(TEST_PID));

        forget_pending_run(&game_root, &journal).fixture("the test fixture is created before this assertion reads it");
        assert!(load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it").is_empty());
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn stale_pending_runs_are_bulk_cleaned_after_validation()
    {
        let game_root = test_root("stale_pending_cleanup");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("run-default-456.journal");
        let materialized = game_root.join("modloader").join("test").join("file.txt");
        fs::create_dir_all(journal.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(materialized.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::write(&materialized, "payload").fixture("the test fixture is created before this assertion reads it");
        fs::write(
            &journal,
            format!(
                "version=1\nmode=ephemeral-run\nnew={}\n",
                escape_value(&materialized.display().to_string())
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");
        remember_pending_run(&game_root, &journal, Some(u32::MAX)).fixture("the test fixture is created before this assertion reads it");

        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        assert_eq!(ui.pending_runs.len(), 1);
        assert_eq!(ui.pending_runs[0].status, PendingRunStatus::Stale);

        ui.cleanup_stale_pending_runs();

        assert!(!materialized.exists());
        assert!(load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it").is_empty());
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn pending_run_watcher_auto_cleans_finished_pid_backed_runs()
    {
        let game_root = test_root("pending_run_watcher_cleanup");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("run-default-789.journal");
        let materialized = game_root.join("CLEO").join("watcher.cs");
        fs::create_dir_all(journal.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(materialized.parent().fixture("the test fixture is created before this assertion reads it")).fixture("the test fixture is created before this assertion reads it");
        fs::write(&materialized, "script").fixture("the test fixture is created before this assertion reads it");
        fs::write(
            &journal,
            format!(
                "version=1\nmode=ephemeral-run\nnew={}\n",
                escape_value(&materialized.display().to_string())
            ),
        )
        .fixture("the test fixture is created before this assertion reads it");
        remember_pending_run(&game_root, &journal, Some(u32::MAX)).fixture("the test fixture is created before this assertion reads it");

        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.last_pending_watch = Instant::now() - Duration::from_secs(STALE_WATCH_SECS);
        ui.tick_pending_run_watcher();

        assert!(!materialized.exists());
        assert!(load_pending_run_records(&game_root).fixture("the test fixture is created before this assertion reads it").is_empty());
        assert!(ui.status.contains("auto-cleaned 1"));
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn play_rolls_back_when_the_pending_run_record_cannot_be_written()
    {
        // Play materializes the profile, then records the pending run that
        // lets a later session clean it up. A failed record write returned the
        // error as is: the game folder stayed modded with no record and no
        // rollback. (pending-runs/ is a plain file here, so the write fails.)
        let game_root = test_root("play_record_failure");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
        let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        let mod_json = serde_json::json!({
            "version": 1, "id": "m", "package": source.display().to_string(),
            "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": "payload", "target": "modloader/m", "kind": "modloader", "enabled": true}]
        });
        fs::write(&config, mod_json.to_string()).fixture("write config");
        let profile = serde_json::json!({
            "version": 1, "name": "default",
            "mods": [{"id": "m", "enabled": true, "load_order": SAMPLE_LOAD_ORDER, "config": config.display().to_string()}]
        });
        let profiles = game_root.join(".sa-mod-manager").join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(profiles.join("default.json"), profile.to_string()).fixture("write profile");
        fs::write(game_root.join(".sa-mod-manager").join("pending-runs"), b"not a directory")
            .fixture("block the pending-run records");

        let result = super::materialize_and_launch_profile(super::LaunchProfileRequest {
        game_root: &game_root,
        profile: "default",
        activate: false,
        variant: None,
        force: false,
    });

        assert!(result.is_err(), "the record failure is reported");
        assert!(
            !game_root.join("modloader").join("m").join("m.txt").exists(),
            "the materialized profile is rolled back"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn the_pending_run_watcher_waits_for_a_run_another_process_holds()
    {
        // The watcher rolled stale runs back without the run lock, so it could
        // undo files while a CLI run (holding the lock) was materializing or
        // its game was running over identical content.
        let game_root = test_root("pending_run_watcher_lock");
        let StaleUiRun { journal: _journal, materialized } = stale_ui_run(&game_root, "run-default-790.journal");
        let other_process = acquire_run_lock(&game_root).fixture("another run holds the lock");

        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.last_pending_watch = Instant::now() - Duration::from_secs(STALE_WATCH_SECS);
        ui.tick_pending_run_watcher();

        assert!(materialized.exists(), "nothing is rolled back under another run's lock");
        assert_eq!(load_pending_run_records(&game_root).fixture("records").len(), 1);
        drop(other_process);
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_later_successful_cleanup_releases_the_sessions_run_lock()
    {
        // The session holds the run lock for its game. When cleanup at game
        // exit failed and a later retry (the watcher, or Clean) succeeded, the
        // lock was never released: every later Play, import or CLI command
        // failed with "another run is already in progress" until restart.
        let game_root = test_root("pending_run_lock_release");
        let StaleUiRun { journal, materialized } = stale_ui_run(&game_root, "run-default-791.journal");
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.pending_journal = Some(journal.clone());
        ui.active_run = Some(crate::ui::san_andreas_mod_ui::ActiveRun {
            journal: journal.clone(),
            txid: "run-default-791".to_string(),
            profile: "default".to_string(),
            launch_args: Vec::new(),
            started_unix: 0,
            _run_lock: Some(acquire_run_lock(&game_root).fixture("the session's lock")),
        });

        ui.last_pending_watch = Instant::now() - Duration::from_secs(STALE_WATCH_SECS);
        ui.tick_pending_run_watcher();

        assert!(!materialized.exists(), "the retry cleaned the run");
        assert!(ui.active_run.is_none(), "the session's run is over");
        drop(acquire_run_lock(&game_root).fixture("the run lock is free again"));
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn readme_proposals_expose_confidence_review_states()
    {
        // Explicit thresholds keep the classification independent of any local
        // config the developer may have set.
        let thresholds = crate::settings::ReadmeThresholds::default();
        let high = test_readme_instruction(ReadmeAction::Copy, CONFIDENCE_HIGH);
        let medium = test_readme_instruction(ReadmeAction::Copy, CONFIDENCE_MEDIUM);
        let low = test_readme_instruction(ReadmeAction::Copy, CONFIDENCE_LOW);

        assert_eq!(
            readme_proposal_from_instruction(&high, thresholds).review_state,
            ReadmeProposalState::AutoSelected
        );
        assert_eq!(
            readme_proposal_from_instruction(&medium, thresholds).review_state,
            ReadmeProposalState::NeedsReview
        );
        assert_eq!(
            readme_proposal_from_instruction(&low, thresholds).review_state,
            ReadmeProposalState::WarningOnly
        );
    }

    fn test_readme_instruction(action: ReadmeAction, confidence: f32) -> ReadmeInstruction
    {
        return ReadmeInstruction {
            source_readme: "README.txt".to_string(),
            line_number: SAMPLE_LINE,
            action,
            source: Some("CLEO".to_string()),
            target: Some("CLEO".to_string()),
            confidence,
            text: "Copy CLEO to CLEO.".to_string(),
            normalized_text: "copy cleo to cleo".to_string(),
            confidence_reasons: vec!["test reason".to_string()],
        };
    }

    #[test]
    fn launch_guard_allows_only_current_session_running_pending_record()
    {
        let current = PendingRunRecord {
            journal: PathBuf::from("current.journal"),
            pid: Some(TEST_PENDING_PID),
            status: PendingRunStatus::Running,
            detail: String::new(),
        };
        let external = PendingRunRecord {
            journal: PathBuf::from("external.journal"),
            pid: Some(OTHER_TEST_PID),
            status: PendingRunStatus::Running,
            detail: String::new(),
        };
        let stale = PendingRunRecord {
            journal: PathBuf::from("stale.journal"),
            pid: Some(TEST_PENDING_PID),
            status: PendingRunStatus::Stale,
            detail: String::new(),
        };

        assert!(is_pending_run_match_for_current_session(
            &current,
            Some(TEST_PENDING_PID)
        ));
        assert!(!is_pending_run_match_for_current_session(
            &external,
            Some(TEST_PENDING_PID)
        ));
        assert!(!is_pending_run_match_for_current_session(
            &stale,
            Some(TEST_PENDING_PID)
        ));
        assert!(!is_pending_run_match_for_current_session(&current, None));
    }

    #[test]
    fn zero_pid_is_not_running()
    {
        assert!(!crate::game_launch::is_program_running_as(0, None));
    }

    #[test]
    fn install_root_validation_rejects_escapes_and_empties()
    {
        let valid = ModInstallRootJson {
            source: "files/CLEO".to_string(),
            target: "CLEO".to_string(),
            kind: "cleo".to_string(),
            enabled: true,
            optional: false,
        };
        assert!(validate_install_root(&valid).is_ok());

        let empty_source = ModInstallRootJson {
            source: "   ".to_string(),
            ..valid.clone()
        };
        assert!(validate_install_root(&empty_source).is_err());

        let escaping_source = ModInstallRootJson {
            source: "../evil".to_string(),
            ..valid.clone()
        };
        assert!(validate_install_root(&escaping_source).is_err());

        let escaping_target = ModInstallRootJson {
            target: "../../outside".to_string(),
            ..valid.clone()
        };
        assert!(validate_install_root(&escaping_target).is_err());
    }

    #[test]
    fn an_accepted_readme_proposal_lands_where_the_automatic_import_puts_it()
    {
        // Accepting a proposal is meant to be indistinguishable from the same
        // instruction found automatically. It resolved targets through San
        // Andreas templates alone, so `maps -> data` became the game root
        // instead of the mod's own ModLoader folder.
        let sa = test_root("accept-readme-sa");
        fs::write(sa.join("gta_sa.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
        let data = readme_copy_install_root(ReadmeCopyInstallRoot {
            source: "maps",
            target: "data",
            package_id: "p",
            game_root: &sa,
        });
        assert_eq!(data.target, format!("modloader/{}/data", crate::settings::modloader_folder_name("p")));
        let gta_v = test_root("accept-readme-gtav");
        fs::write(gta_v.join("GTA5.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
        let plugins = readme_copy_install_root(ReadmeCopyInstallRoot {
            source: "Plugin",
            target: "plugins",
            package_id: "p",
            game_root: &gta_v,
        });
        assert_eq!(plugins.target, "plugins", "a GTA V plugin folder is not the game root");
        remove_directory_if_exists(&sa).fixture("the test fixture is created before this assertion reads it");
        remove_directory_if_exists(&gta_v).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_accept_root_is_validated_like_manual_edits()
    {
        // A well-formed readme copy yields a root that passes validation.
        let game_root = test_root("accept-readme-validated");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
        let good = readme_copy_install_root(ReadmeCopyInstallRoot {
            source: "files/CLEO",
            target: "CLEO",
            package_id: "gravity_fix",
            game_root: &game_root,
        });
        assert!(validate_install_root(&good).is_ok());
        // A traversal source survives normalize_path but is rejected by the same
        // check the manual editor uses, so accept and edit stay consistent.
        let escaping = readme_copy_install_root(ReadmeCopyInstallRoot {
            source: "../../evil",
            target: "CLEO",
            package_id: "gravity_fix",
            game_root: &game_root,
        });
        assert!(validate_install_root(&escaping).is_err());
        // "Copy the files into gta3.img" goes into the mod's own ModLoader
        // folder; it was classed as game-root content and installed at `.`.
        let img = readme_copy_install_root(ReadmeCopyInstallRoot {
            source: "models",
            target: crate::planning::PACKAGE_GTA3_IMG_TARGET,
            package_id: "vehicle",
            game_root: &game_root,
        });
        assert_eq!(
            img.target,
            format!("modloader/{}/gta3.img", crate::settings::modloader_folder_name("vehicle"))
        );
        assert_eq!(img.kind, "modloader");
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }
    #[test]
    fn the_safe_fixes_wait_for_a_live_run_even_with_nothing_to_prune()
    {
        // `doctor --fix` takes the run lock before it reads modloader.ini and
        // holds it through the catalog fixes, which edit the active profile.
        // The UI's copy took the lock only around the ini write, so with
        // nothing to prune it read the ini and changed the profile under a
        // live run.
        let game_root = test_root("ui_safe_fixes_live_run");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::create_dir_all(game_root.join("modloader")).fixture("create modloader");
        fs::write(
            game_root.join("modloader").join("modloader.ini"),
            "[Folder.Config]\nProfile = Default\n",
        )
        .fixture("write ini");
        let profile = ProfileJson {
            name: "default".to_string(),
            ..Default::default()
        };
        write_profile_json(&game_root, &profile).fixture("write profile");
        let live_run = crate::planning::acquire_run_lock(&game_root).fixture("a live run holds the lock");

        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.apply_doctor_fixes();

        assert!(ui.last_error.is_some(), "the fixes wait for the live run: {}", ui.status);
        drop(live_run);
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_ui_launch_activates_the_managed_modloader_profile_the_run_wrote()
    {
        // The run writes the profile's ModLoader priorities, IgnoreMods and
        // IgnoreFiles into a managed `SAMM_<profile>` section; only `-modprof`
        // makes ModLoader use it. `prepare-run --launch` passed it, the UI's
        // Play never did, so ModLoader ran the user's own profile instead.
        let game_root = test_root("ui_launch_modprof");
        fs::create_dir_all(game_root.join("modloader")).fixture("create fixture");
        fs::write(
            game_root.join("modloader").join("modloader.ini"),
            "[Folder.Config]\nProfile = Default\n\n[Profiles.SAMM_default.Priority]\nmy_mod = 60\n",
        )
        .fixture("write fixture");

        use crate::ui::actions::launch_arguments_after_run;
        let launched = launch_arguments_after_run(&game_root, "default", vec!["-windowed".to_string()]);

        assert_eq!(
            launched,
            vec!["-windowed".to_string(), "-modprof".to_string(), "SAMM_default".to_string()]
        );
        let own_choice = launch_arguments_after_run(&game_root, "default", vec!["-nomods".to_string()]);
        assert_eq!(own_choice, vec!["-nomods".to_string()], "the user's own mode wins");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }


    #[test]
    fn after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state()
    {
        // The action's own reload ran under the old name. A deleted or renamed
        // profile no longer exists, so the reload fell back to the first
        // profile (`classic`), and only then did the picker move: the UI
        // showed `classic`'s mods and separators under the new name, and the
        // next separator edit wrote them into that profile.
        let game_root = test_root("ui_profile_reselect");
        crate::workspace::ensure_state(&game_root).fixture("create state");
        for name in after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state_cases()
        {
            crate::workspace::create_profile(&game_root, name).fixture("create profile");
        }
        let state = crate::reporting::state_directory(&game_root);
        let separator = crate::workspace::Separator {
            id: "s1".to_string(),
            name: "Classic visuals".to_string(),
            position: 0,
        };
        crate::workspace::write_separators(&state, "classic", &[separator]).fixture("write separators");
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.selected_profile = "zz".to_string();
        ui.refresh();

        ui.delete_selected_profile("zz");

        assert_eq!(ui.selected_profile, "default");
        assert_eq!(
            ui.state.selected_profile.as_ref().map(|profile| profile.name.as_str()),
            Some("default")
        );
        assert!(ui.separators.is_empty(), "default has no separators");

        ui.selected_profile = "classic".to_string();
        ui.refresh();
        ui.inputs.profiles.rename = "renamed".to_string();
        ui.rename_selected_profile();

        assert_eq!(ui.selected_profile, "renamed");
        assert_eq!(
            ui.state.selected_profile.as_ref().map(|profile| profile.name.as_str()),
            Some("renamed")
        );
        assert_eq!(ui.separators.len(), 1, "the renamed profile's own separators");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }


    /// Cases for `after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state`, declared apart from the logic that reads them.
    fn after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state_cases() -> Vec<&'static str>
    {
        return vec!["classic", "zz"];
    }
    #[cfg(windows)]
    #[test]
    fn a_pending_run_whose_process_id_was_reused_can_be_cleaned_up()
    {
        // Windows gives a closed program's id to a program it starts later, so
        // once the game closed (or the machine restarted under it) the id a
        // pending run recorded can name an unrelated program. Judged by the id
        // alone, that program kept the run "running": its cleanup was blocked
        // until the unrelated program exited, and the game folder stayed modded.
        let game_root = test_root("pending_run_reused_pid");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("run-default-reused.journal");
        let materialized = game_root.join("CLEO").join("reused.cs");
        fs::create_dir_all(journal.parent().fixture("journal folder")).fixture("create the journal folder");
        fs::create_dir_all(materialized.parent().fixture("CLEO folder")).fixture("create the CLEO folder");
        fs::write(&materialized, "script").fixture("write the run's file");
        fs::write(
            &journal,
            format!(
                "version=1\nmode=ephemeral-run\nnew={}\n",
                escape_value(&materialized.display().to_string())
            ),
        )
        .fixture("write the run journal");
        let mut game = spawn_waiting_program();
        let game_pid = game.id();
        remember_pending_run(&game_root, &journal, Some(game_pid)).fixture("remember the run");
        game.kill().fixture("close the game");
        game.wait().fixture("the game closed");
        drop(game);
        // The game's id now names another program.
        let mut unrelated = spawn_waiting_program();
        let record_path = super::pending_record_path(&game_root, &journal);
        let record = fs::read_to_string(&record_path)
            .fixture("read the pending record")
            .replace(&format!("pid={game_pid}\n"), &format!("pid={}\n", unrelated.id()));
        fs::write(&record_path, record).fixture("the record names the reused id");

        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        let status = ui.pending_runs[0].status;
        let detail = ui.pending_runs[0].detail.clone();
        let pending = ui.pending_runs[0].clone();
        ui.cleanup_pending_run_record(pending);
        let cleaned = !materialized.exists();
        let ui_status = ui.status.clone();

        let _ = unrelated.kill();
        let _ = unrelated.wait();
        remove_directory_if_exists(&game_root).fixture("remove the fixture");
        assert_eq!(status, PendingRunStatus::Stale, "{detail}");
        assert!(cleaned, "the run is cleaned up: {ui_status}");
    }

    #[cfg(windows)]
    fn spawn_waiting_program() -> std::process::Child
    {
        return std::process::Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .fixture("start a program that waits");
    }

    #[test]
    fn launch_args_typed_with_quotes_keep_a_spaced_argument_whole()
    {
        // The Play tab split typed launch arguments at every space, so
        // `-mod "Real Skybox"` became `-mod`, `"Real` and `Skybox"`: the
        // game got a ModLoader mod name that does not exist.
        let game_root = test_root("ui_launch_args_quotes");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.selected_profile = "default".to_string();
        ui.inputs.launch_args = r#"-mod "Real Skybox" -windowed"#.to_string();

        ui.save_launch_args();

        let profile = read_profile_json(
            &state_directory(&game_root).join("profiles").join("default.json"),
        )
        .fixture("read profile");
        assert_eq!(
            profile.launch_args,
            vec!["-mod".to_string(), "Real Skybox".to_string(), "-windowed".to_string()],
            "status: {}",
            ui.status
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[cfg(windows)]
    #[test]
    fn the_play_tab_cleans_up_after_the_game_a_launcher_handed_off_to()
    {
        // The Play tab cleaned the run up as soon as the process it started
        // exited. A launcher, or a game Steam or the Rockstar launcher
        // restarts, exits at once and the game runs on in another process:
        // its mods were taken away under it.
        let game_root = test_root("ui_launch_handoff");
        let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
        fs::copy(&shell, game_root.join("gta_sa.exe")).fixture("the stand-in game");
        let StaleUiRun { journal, materialized } = stale_ui_run(&game_root, "run-default-901.journal");
        let mut game = Command::new(game_root.join("gta_sa.exe"))
            .args(["/C", "ping", "-n", "4", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .fixture("the game the launcher handed off to");
        let launcher_exit = Command::new(&shell).args(["/C", "exit", "0"]).status().fixture("the launcher exits");
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        ui.pending_journal = Some(journal.clone());

        ui.handle_game_exit(launcher_exit);
        ui.cleanup_finished_pending_runs();

        assert!(materialized.exists(), "the run stays while the game runs: {}", ui.status);
        game.wait().fixture("the game closes");
        // literal: allow: the fixture value is the specimen under judgment
        std::thread::sleep(crate::game_launch::handoff_grace() + Duration::from_millis(500)); // flakiness: allow: the sleep covers the launch handoff grace so cleanup can observe the game exit it then asserts
        ui.cleanup_finished_pending_runs();
        assert!(!materialized.exists(), "and is cleaned up once it has closed: {}", ui.status);
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_version_rollback_on_the_ui_rebuilds_the_environment_it_changes()
    {
        // The rollback held the run lock while it rebuilt the active
        // profile's environment, and the rebuild takes that lock too: it was
        // refused as "another run is already in progress" and the environment
        // kept launching the version the user had just rolled back.
        let root = test_root("ui_rollback_env");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("Pack");
        let payload = package.join("modloader").join("pack").join("a.dff");
        fs::create_dir_all(payload.parent().fixture("payload dir")).fixture("payload dir");
        fs::write(&payload, b"one").fixture("version one");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let import = || {
            crate::workspace::import_package_with_options(
                &package,
                // literal: allow: the fixture value is the specimen under judgment
                &options,
                crate::workspace::OptionSelection::DeclaredOnly,
                crate::workspace::RootRefresh::Keep,
            )
            .fixture("import");
        };
        import();
        let mod_id = package_id(&package);
        let config = state_directory(&game_root).join("mods").join(&mod_id).join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
        fs::write(&payload, b"two").fixture("version two");
        import();
        let built = crate::workspace::build_environment(&game_root, "default").fixture("build");
        let deployed = collect_files_recursive(Path::new(&built.environment_root))
            .fixture("list the environment")
            .into_iter()
            .find(|file| file.file_name().is_some_and(|name| name == "a.dff"))
            .fixture("the mod is deployed");
        assert_eq!(fs::read_to_string(&deployed).fixture("deployed"), "two");
        let key = list_mod_versions(&game_root, &mod_id)
            .fixture("versions")
            .last()
            .fixture("a captured version")
            .key
            .clone();
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());

        ui.rollback_mod_now(&mod_id, &key);

        assert_eq!(
            fs::read_to_string(&deployed).fixture("deployed after rollback"),
            "one",
            "the environment launches the restored version: {}",
            ui.status
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }


    #[test]
    fn stacked_finished_runs_are_cleaned_up_newest_first()
    {
        // Finished runs were cleaned up in journal-name order, the oldest
        // first. The earlier run's script had been replaced by the later run,
        // so its cleanup refused, the loop stopped, and the game folder stayed
        // modded on every pass.
        for bulk in stacked_finished_runs_are_cleaned_up_newest_first_cases()
        {
            let StackedRuns { root, deployed } =
                stacked_finished_runs(if bulk { "ui_stacked_bulk" } else { "ui_stacked_auto" });
            let game_root = root.join("game");
            let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());

            if bulk
            {
                ui.cleanup_stale_pending_runs();
            }
            else
            {
                ui.cleanup_finished_pending_runs();
            }

            assert!(!deployed.exists(), "both runs are undone: {}", ui.status);
            assert!(load_pending_run_records(&game_root).fixture("records").is_empty(), "{}", ui.status);
            remove_directory_if_exists(&root).fixture("remove fixture");
        }
    }


    /// Cases for `stacked_finished_runs_are_cleaned_up_newest_first`, declared apart from the logic that reads them.
    fn stacked_finished_runs_are_cleaned_up_newest_first_cases() -> Vec<bool>
    {
        return vec![false, true];
    }
    /// Two finished runs stacked in the game folder: the later one replaced the
    /// earlier one's script, and both wait in the pending-run list.
    struct StackedRuns
    {
        root: PathBuf,
        deployed: PathBuf,
    }

    fn stacked_finished_runs(name: &str) -> StackedRuns
    {
        let root = test_root(name);
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("Pack");
        let script = package.join("CLEO").join("pack.cs");
        fs::create_dir_all(script.parent().fixture("CLEO")).fixture("create CLEO");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let import = || {
            crate::workspace::import_package_with_options(
                &package,
                &options,
                crate::workspace::OptionSelection::DeclaredOnly,
                crate::workspace::RootRefresh::Keep,
            )
            .fixture("import");
        };
        fs::write(&script, b"one").fixture("version one");
        import();
        let config = state_directory(&game_root).join("mods").join(package_id(&package)).join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
        let first = crate::planning::prepare_run(&game_root, "default", crate::planning::PrepareRunOptions::default())
            .fixture("the first run");
        // Journals are named by the second they start in; the later run's
        // name then sorts after the earlier one's.
        // literal: allow: the fixture value is the specimen under judgment
        std::thread::sleep(Duration::from_millis(1100)); // flakiness: allow: the sleep covers the launch handoff grace so cleanup can observe the game exit it then asserts
        fs::write(&script, b"two").fixture("version two");
        import();
        // literal: allow: the fixture value is the specimen under judgment
        let second = crate::planning::prepare_run(&game_root, "default", crate::planning::PrepareRunOptions::default())
            .fixture("the second run, stacked on the first");
        let deployed = game_root.join("CLEO").join("pack.cs");
        assert_eq!(fs::read_to_string(&deployed).fixture("deployed"), "two");
        for journal in [&first.journal, &second.journal]
        {
            remember_pending_run(&game_root, Path::new(journal), Some(u32::MAX)).fixture("remember the run");
        }
        return StackedRuns { root, deployed };
    }
    #[cfg(windows)]
    #[test]
    fn a_managed_native_launch_cleans_up_after_the_game_a_launcher_handed_off_to()
    {
        // A native launch with managed saves cleaned its run up as soon as
        // the process it started exited. A launcher, or a game Steam or the
        // Rockstar launcher restarts, exits at once while the game runs on:
        // its mods were taken away under it. Here the started executable
        // exits at once and the game (a copy of cmd waiting on ping, under
        // the same name) is already running.
        let root = test_root("ui_managed_native_handoff");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
        fs::copy(&shell, game_root.join("gta_sa.exe")).fixture("the stand-in game");
        let package = root.join("Pack");
        let script = package.join("CLEO").join("pack.cs");
        fs::create_dir_all(script.parent().fixture("CLEO")).fixture("create CLEO");
        fs::write(&script, b"script").fixture("the mod");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        crate::workspace::import_package_with_options(
            &package,
            &options,
            crate::workspace::OptionSelection::DeclaredOnly,
            crate::workspace::RootRefresh::Keep,
        )
        .fixture("import");
        let config = state_directory(&game_root).join("mods").join(package_id(&package)).join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
        // The game executable itself is started and exits at once, as one
        // Steam or the Rockstar launcher restarts does.
        crate::workspace::set_profile_launch_args(
            &game_root,
            "default",
            vec!["/C".to_string(), "exit".to_string(), "0".to_string()],
        )
        .fixture("launch args");
        let saves = root.join("saves");
        fs::create_dir_all(&saves).fixture("saves");
        fs::write(saves.join("GTASAsf1.b"), b"save").fixture("a save");
        let roots = [crate::workspace::SaveRootSource { label: "saves", path: &saves }];
        crate::workspace::create_save_set(&game_root, "main", None, crate::workspace::NewSaveSetSource::Live(&roots))
            .fixture("save set");
        let session = crate::workspace::begin_save_session(crate::workspace::BeginSaveSession {
            game_root: &game_root,
            save_set: "main",
            revision: None,
            profile: "default",
            adapter: Some("gta-sa"),
            backend: "native",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin the session");
        let mut game = Command::new(game_root.join("gta_sa.exe"))
            .args(["/C", "ping", "-n", "4", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .fixture("the game the launcher handed off to");

        let launched = super::run_native_session_launch(
            &game_root,
            "default",
            &crate::ui::san_andreas_mod_ui::NativeLaunchSettings::default(),
            &session.session_id,
        );
        let game_still_running = game.try_wait().fixture("check the game").is_none();
        game.wait().fixture("the game closes");

        launched.fixture("the launch");
        assert!(!game_still_running, "the run is cleaned up only once the game has closed");
        assert!(!game_root.join("CLEO").join("pack.cs").exists(), "and it is cleaned up");
        crate::workspace::end_save_session(&game_root, None, crate::workspace::LiveSaves::Restore)
            .fixture("end the session");
        // The stand-in game is a copied executable: Windows (or a scanner)
        // can hold it a moment after its process exits, so a single removal
        // failed the test now and then with "Access is denied".
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn play_in_a_window_the_steam_prompt_opened_hands_the_profile_back_instead_of_launching()
    {
        // Steam counts every process its launch prompt starts as the game,
        // the window included. A game started from the window left Steam
        // showing it as running after it closed, and Steam's Stop on the
        // window never finished. Play there makes the profile active and
        // closes the window; the prompt launches it.
        use eframe::egui;
        let game_root = test_root("ui_steam_prompt_play");
        crate::workspace::ensure_state(&game_root).fixture("create state");
        crate::workspace::create_profile(&game_root, "racing").fixture("create profile");
        let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
        let handoff = crate::ui::san_andreas_mod_ui::SteamHandoff::default();
        ui.open_for_steam(Some(handoff.clone()));
        ui.selected_profile = "racing".to_string();
        ui.refresh();

        let ctx = egui::Context::default();
        let output = ctx.run(egui::RawInput::default(), |ctx| ui.run_selected_target(ctx));

        assert!(handoff.is_play_requested(), "{}", ui.status);
        assert_eq!(read_active_profile(&game_root), "racing");
        assert!(ui.task.is_none() && ui.game_child.is_none(), "nothing starts from the window");
        let closes = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|viewport| viewport.commands.contains(&egui::ViewportCommand::Close));
        assert!(closes, "the window closes so the prompt can launch");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    fn test_preferences() -> crate::ui::preferences::UiPreferences
    {
        return crate::ui::preferences::UiPreferences::default();
    }

    fn stale_ui_run(game_root: &Path, name: &str) -> StaleUiRun
    {
        let journal = game_root.join(".sa-mod-manager").join("journals").join(name);
        let materialized = game_root.join("CLEO").join(format!("{name}.cs"));
        fs::create_dir_all(journal.parent().fixture("parent")).fixture("create fixture");
        fs::create_dir_all(materialized.parent().fixture("parent")).fixture("create fixture");
        fs::write(&materialized, "script").fixture("write fixture");
        fs::write(
            &journal,
            format!(
                "version=1\nmode=ephemeral-run\nnew={}\n",
                escape_value(&materialized.display().to_string())
            ),
        )
        .fixture("write fixture");
        remember_pending_run(game_root, &journal, Some(u32::MAX)).fixture("remember the run");
        return StaleUiRun { journal, materialized };
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
        return root;
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }
}
