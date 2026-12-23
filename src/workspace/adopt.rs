use crate::prelude::*;

mod loose_folders;
mod saints_row;
mod manager_mods;
mod modloader_candidates;
mod game_inventory;
mod adopted_profile;
mod identity_overrides;
mod local_packages;
mod live_folders;

use self::loose_folders::{collect_package_adopt, collect_spec_adopt};
use self::saints_row::collect_mods_tree_adopt;
#[cfg(test)]
use self::saints_row::matched_manager_mod;
use self::manager_mods::{manager_mod_folders, manager_mod_ids};
use self::modloader_candidates::modloader_candidates;
use self::game_inventory::{bootstrap_and_root_asis, count_files, direct_changes};
pub(crate) use self::adopted_profile::{AdoptApply, ProfileMerge, apply_adopt};
use self::identity_overrides::{adopt_existing_matched, AdoptMatchRequest, identity_root_overrides};
use self::local_packages::{local_package_configs, create_local_package};
use self::live_folders::{AdoptRoots, adopt_roots_for, live_folder};

/// Adopt confidence by evidence strength, strongest first.
const CONFIDENCE_EXACT_ID: f32 = 0.9;
const CONFIDENCE_MANAGER_TARGET: f32 = 0.95;
const CONFIDENCE_NAME_MATCH: f32 = 0.6;

/// One installed `modloader/<folder>` the manager can describe without copying.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct AdoptCandidate
{
    pub(crate) folder: String,
    pub(crate) path: String,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
    pub(crate) matched_mod: Option<String>,
    pub(crate) confidence: f32,
    pub(crate) evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DirectChange
{
    pub(crate) path: String,
    pub(crate) bytes: u64,
    pub(crate) mtime_unix: u64,
}

/// A read-only description of the installed game state. `adopt` never copies or
/// mutates anything; it is the inverse of materialization for review.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct AdoptReport
{
    pub(crate) version: u32,
    pub(crate) game_root: String,
    pub(crate) profile: String,
    pub(crate) candidates: Vec<AdoptCandidate>,
    pub(crate) bootstrap: Vec<String>,
    pub(crate) root_asis: Vec<String>,
    pub(crate) cleo_files: usize,
    pub(crate) direct_changes: Vec<DirectChange>,
    pub(crate) warnings: Vec<String>,
}

pub(crate) fn collect_adopt_report(game_root: &Path) -> Result<AdoptReport, AppError>
{
    if !game_root.is_dir()
    {
        return Err(AppError::Usage(format!(
            "game folder does not exist: {}",
            game_root.display()
        )));
    }
    let context = crate::game::GameContext::resolve(game_root);
    if let Some(install) = context.install.as_ref()
    {
        let Some(spec) = context.compiled_adopt_spec() else
        {
            return Ok(collect_spec_adopt(
                game_root,
                install.adapter.as_str(),
                install.variants.len(),
                None,
            ));
        };
        return match spec.style.unwrap_or(AdoptStyle::Loose)
        {
            AdoptStyle::ModsTree =>
            {
                Ok(collect_mods_tree_adopt(
                    game_root,
                    install.adapter.as_str(),
                    Some(&spec),
                ))
            }
            AdoptStyle::Modloader => collect_modloader_adopt(game_root, Some(&spec)),
            AdoptStyle::Loose => Ok(collect_spec_adopt(
                game_root,
                install.adapter.as_str(),
                install.variants.len(),
                Some(&spec),
            )),
        };
    }
    else if let Some(external) = context.external_install()
    {
        let spec = context.adopt_spec();
        if let Some(spec) = spec.as_ref()
        {
            match spec.style
            {
                Some(AdoptStyle::ModsTree) =>
                {
                    return Ok(collect_mods_tree_adopt(
                        game_root,
                        external.game.as_str(),
                        Some(spec),
                    ));
                }
                Some(AdoptStyle::Modloader) =>
                {
                    return collect_modloader_adopt(game_root, Some(spec));
                }
                Some(AdoptStyle::Loose) | None => {}
            }
        }
        return Ok(collect_package_adopt(
            game_root,
            &external,
            spec.as_ref(),
        ));
    }
    return Ok(collect_unrecognized_adopt(game_root));
}

/// A folder no loaded package recognizes has no declared mod layout to adopt:
/// report empty inventory and name the missing package capability rather than
/// falling back to a compiled ModLoader scan.
fn collect_unrecognized_adopt(game_root: &Path) -> AdoptReport
{
    return AdoptReport {
        version: 1,
        game_root: game_root.display().to_string(),
        profile: read_active_profile(game_root),
        candidates: Vec::new(),
        bootstrap: Vec::new(),
        root_asis: Vec::new(),
        cleo_files: 0,
        direct_changes: Vec::new(),
        warnings: vec![
            "No loaded package recognizes this game folder; install or configure its game package to adopt mod folders."
                .to_string(),
        ],
    };
}

/// Adopt `modloader/<name>` folders and the runtime layer around them.
fn collect_modloader_adopt(
    game_root: &Path,
    spec: Option<&crate::capabilities::package_store::AdoptSpec>,
) -> Result<AdoptReport, AppError>
{
    let profile = read_active_profile(game_root);
    let known_folders = manager_mod_folders(game_root);
    let known_ids = manager_mod_ids(game_root);
    let ignored_folders: &[String] = spec
        .map(|spec| spec.ignored_folders.as_slice())
        .unwrap_or(&[]);
    let mut candidates = modloader_candidates(game_root, &known_folders, &known_ids, ignored_folders)?;
    candidates.sort_by(|left, right| left.folder.cmp(&right.folder));
    let inventory = bootstrap_and_root_asis(game_root, spec);
    let mut bootstrap = inventory.bootstrap;
    if let Some(spec) = spec
    {
        for item in &spec.bootstrap
        {
            if game_root.join(&item.path).exists()
            {
                let line = format!("{}: {}", item.label, item.path);
                if !bootstrap.contains(&line)
                {
                    bootstrap.push(line);
                }
            }
        }
    }
    let root_asis = inventory.root_asis;
    let cleo_files = spec
        .and_then(|spec| spec.counted_folder.as_ref())
        .map_or(0, |folder| count_files(&game_root.join(folder)));
    let direct_changes = direct_changes(game_root, spec);
    let mut warnings = Vec::new();
    let loader_label = crate::model::ContentCategory::viewer_label(ContentViewerKind::LoaderFolders, "Loader");
    if !crate::workspace::modloader_layout(game_root)
        .is_some_and(|layout| layout.folder.is_dir())
    {
        warnings.push(format!("No {loader_label} folder found; nothing to adopt there."));
    }
    if candidates.iter().any(|candidate| candidate.matched_mod.is_none())
    {
        warnings.push(format!(
            "Some {loader_label} folders do not match a manager mod; they are listed as local/unmatched."
        ));
    }
    if !direct_changes.is_empty()
    {
        warnings.push(
            "Direct game-file changes are listed but not attributed; review before adopting."
                .to_string(),
        );
    }
    return Ok(AdoptReport {
        version: 1,
        game_root: game_root.display().to_string(),
        profile,
        candidates,
        bootstrap,
        root_asis,
        cleo_files,
        direct_changes,
        warnings,
    });
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod ignored_folder_tests;
