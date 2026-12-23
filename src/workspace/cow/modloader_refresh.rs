//! Re-rendering a built environment's modloader.ini without a rebuild, and recording the profile it now expresses.

use super::{Serialize, CowEntry, Path, AppError, acquire_run_lock, environment_root, read_manifest, refresh_currency, EnvironmentBuild, activate_environment_modloader, record_overlay_entry, profile_manifest_hash, recipe_digest, write_manifest_file};

/// The re-rendered `modloader.ini`, and why the environment still needs a
/// rebuild when a refresh cannot make it current.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct EnvironmentRefresh
{
    #[serde(flatten)]
    pub(crate) entry: CowEntry,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) rebuild_reason: Option<String>,
}

/// Re-render the environment's ModLoader profile and record the new
/// `modloader.ini` identity in the manifest.
///
/// A profile's disabled/priority set can change without any game content
/// changing, and rebuilding a multi-gigabyte environment to rewrite one ini is
/// wasteful. The environment must already exist; only the manager-owned runtime
/// file and its manifest entry are replaced. A disabled `ModLoader` mod's folder
/// stays in the environment and is switched off with `IgnoreMods`. When the
/// environment then holds what a build would make of the profile, the profile
/// is recorded as current; otherwise it stays stale, with the reason.
pub(crate) fn refresh_environment_modloader(
    game_root: &Path,
    profile_name: &str,
) -> Result<EnvironmentRefresh, AppError>
{
    let _lock = acquire_run_lock(game_root)?;
    let root = environment_root(game_root, profile_name);
    if !root.is_dir()
    {
        return Err(AppError::Usage(format!(
            "environment for `{profile_name}` is not built"
        )));
    }
    let manifest = read_manifest(game_root, profile_name)?.ok_or_else(|| {
        AppError::Usage(format!("environment manifest is missing for `{profile_name}`"))
    })?;
    let currency = refresh_currency(game_root, profile_name, &manifest)?;
    let environment = EnvironmentBuild {
        root: &root,
        game_root,
        profile_name,
    };
    let loader_label = crate::model::ContentCategory::viewer_label(
        crate::model::ContentViewerKind::LoaderFolders,
        "Loader",
    );
    let entry = activate_environment_modloader(&environment, &currency.ignore_folders)?.ok_or_else(
        || return AppError::Tool(format!("could not render the {loader_label} profile")),
    )?;
    record_overlay_entry(game_root, profile_name, &entry)?;
    if currency.rebuild_reason.is_none()
    {
        record_current_profile(game_root, profile_name)?;
    }
    return Ok(EnvironmentRefresh {
        entry,
        rebuild_reason: currency.rebuild_reason,
    });
}

/// Record the profile as the one the environment now expresses, after a
/// refresh found nothing a rebuild would change.
pub(super) fn record_current_profile(game_root: &Path, profile_name: &str) -> Result<(), AppError>
{
    let mut manifest = read_manifest(game_root, profile_name)?.ok_or_else(|| {
        AppError::Usage(format!(
            "environment manifest is missing for `{profile_name}`"
        ))
    })?;
    manifest.profile_hash = profile_manifest_hash(game_root, profile_name).ok();
    manifest.inputs_revision = super::super::profile_inputs_revision(game_root, profile_name).ok();
    manifest.recipe_sha256 = recipe_digest(
        manifest.profile_hash.as_deref(),
        manifest.game_version.as_deref(),
        &manifest.base,
        &manifest.overlay,
    );
    write_manifest_file(game_root, profile_name, &manifest)?;
    return Ok(());
}
