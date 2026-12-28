//! The per-mod details window: gathering its files and readmes, and validating and saving an edited install root.

use crate::model::ModConfigJson;
use crate::prelude::{IndexedMod, ModFile, effective_install_roots, files_of_mod, log_warn};
use super::super::super::window::{
    FileChoice, ModDetailsEdits, ModDetailsTab, ModDetailsView, ManagerWindow,
};
use super::{AppError, list_profile_assets, AssetFilter, BTreeMap, collect_manual_step_collisions, Path, ModInstallRootJson, update_mod_config_install_root, is_readme_name, read_capped, MAX_CONTROL_FILE_BYTES, path_from_package_root, normalize_path};

pub(in crate::actions) const MAX_MOD_DETAILS_READMES: usize = 12;

/// How many of a mod's content targets the details window lists for copying.
pub(in crate::actions) const MOD_COMPOSE_TARGETS_LIMIT: usize = 200;

impl ManagerWindow
{

    /// Open the per-mod info window (MO2's Mod Info dialog). Gathers the mod's
    /// file list and any readme text once, up front; conflicts and roots are read
    /// live while the window is shown.
    pub(crate) fn open_mod_details(&mut self, mod_id: &str)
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
        let files = source_root.as_deref().map(|root| return self.files_kept_in(root, &item.config)).unwrap_or_default();
        let readmes = source_root.as_deref().map(|root| return readmes_among(root, &files)).unwrap_or_default();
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
            file_choice: FileChoice::All,
            readmes,
            source_root,
            new_category: String::new(),
            file_search: String::new(),
            manual_step_peers,
            compose_targets,
            conflict_preview: None,
            step_targets: None,
        });
        self.load_mod_versions(mod_id);
    }

    /// The files of a mod, each with what it is where the profile has them put.
    fn files_kept_in(&self, source_root: &Path, config: &ModConfigJson) -> Vec<ModFile>
    {
        let entry = self.state.selected_profile.as_ref().and_then(|profile| {
            return profile.mods.iter().find(|entry| return entry.id == config.id);
        });
        let overrides = entry.map(|entry| return entry.root_overrides.clone()).unwrap_or_default();
        let kept = IndexedMod {
            id: config.id.clone(),
            source_root: source_root.to_path_buf(),
            roots: effective_install_roots(&config.install_roots, &overrides),
            skip_files: Vec::new(),
        };
        return files_of_mod(&self.game_root(), &kept).unwrap_or_else(|err| {
            log_warn!("could not list the files of {}: {err}", config.id);
            return Vec::new();
        });
    }
}

/// External-tool step paths shared by more than one enabled mod in the selected
/// profile, keyed by lowercase package path so the Steps tab can mark a mod's
/// own steps that collide with another mod.
pub(in crate::actions) fn manual_step_peer_map(ui: &ManagerWindow) -> BTreeMap<String, Vec<String>>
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

impl ManagerWindow
{
    /// Validate then persist an edited install root. Returns whether it was saved
    /// so the caller can keep an invalid edit open for correction.
    pub(crate) fn should_save_mod_install_root(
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

/// The texts among the files of a mod that say what it is, with what they say.
fn readmes_among(root: &Path, files: &[ModFile]) -> Vec<(String, String)>
{
    let mut readmes = Vec::new();
    for file in files
    {
        push_mod_details_readme(&root.join(&file.path), &file.path, &mut readmes);
    }
    return readmes;
}

pub(in crate::actions) fn push_mod_details_readme(path: &Path, relative: &str, readmes: &mut Vec<(String, String)>)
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

/// Reject an install root before it reaches disk: source and target must be
/// non-empty relative paths with no `..` escape or drive-letter, the same
/// containment rule the installer enforces. `kind` comes from a fixed dropdown,
/// so it needs no check here.
pub(in crate::actions) fn validate_install_root(root: &ModInstallRootJson) -> Result<(), AppError>
{
    validate_install_root_path(InstallRootPathField { label: "source", value: &root.source })?;
    return validate_install_root_path(InstallRootPathField { label: "target", value: &root.target });
}

pub(in crate::actions) struct InstallRootPathField<'a>
{
    pub(in crate::actions) label: &'a str,
    pub(in crate::actions) value: &'a str,
}

pub(in crate::actions) fn validate_install_root_path(field: InstallRootPathField<'_>) -> Result<(), AppError>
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
