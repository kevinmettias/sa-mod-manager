//! Building an environment: the entry points, build options, progress and report, and the run preflight.

use super::{Serialize, CowStats, Path, AppError, ForceMode, acquire_run_lock, build_environment_with_options_and_progress_locked};

#[derive(Clone, Debug, Serialize)]
pub struct CowBuildReport
{
    pub profile: String,
    pub environment_root: String,
    pub manifest_path: String,
    pub recipe_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_version: Option<String>,
    /// Whether nothing in the environment shares storage with the install or,
    /// through a linking strategy, with the mod library.
    pub write_isolated: bool,
    pub stats: CowStats,
}

/// Apply the profile's line patches inside the environment, as a run applies
/// them to the game. A patched file is written through a staging file, never
/// in place through a link into the install, and becomes an overlay entry the
/// launch check verifies.
/// The environment being built: its staging root and the profile it mirrors.
pub(super) struct EnvironmentBuild<'a>
{
    pub(super) root: &'a Path,
    pub(super) game_root: &'a Path,
    pub(super) profile_name: &'a str,
}

/// Build an environment that is a true write barrier: no base file is
/// hardlinked. Large assets are block-cloned where supported and copied where
/// not.
#[cfg(test)]
pub fn build_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowBuildReport, AppError>
{
    return build_environment_with_options(
        game_root,
        profile_name,
        CowBuildOptions::default(),
    );
}

/// Build a copy-on-write environment for one profile: a separate game root made
/// from hardlinked/copied base files plus the profile's placement plan. The base
/// install is never written to. The build is staged and renamed into place.
#[derive(Clone, Copy, Debug)]
pub struct CowBuildOptions
{
    /// Opt-in space saving: hardlink large base assets instead of isolating
    /// them. A hardlink shares its inode with the install, so it is not a write
    /// barrier and is never the default for an environment build.
    pub hardlink: bool,
    /// Hash hardlinked base files at build time so verification can detect an
    /// in-place write through the environment (costs a full read of them).
    pub hash_links: bool,
    /// Isolate large base assets with an NTFS block clone (separate extents,
    /// near-zero initial space) instead of a hardlink; falls back to a full
    /// copy where cloning is unsupported. Implies no hardlinks.
    pub clone: bool,
    /// Whether the profile's preflight blockers are overridden, as
    /// `prepare-run --force` overrides them for a native run.
    pub force: ForceMode,
}

impl Default for CowBuildOptions
{
    fn default() -> Self
    {
        return Self {
            // Isolated by default: block-clone large assets where the volume
            // supports it and copy the rest. Hardlinking is opt-in.
            hardlink: false,
            hash_links: false,
            clone: true,
            force: ForceMode::Unforced,
        };
    }
}

/// Build progress for a long copy/clone. The UI shows this while a large
/// environment is created in the background.
#[derive(Clone, Debug, Default, Serialize)]
pub struct CowBuildProgress
{
    /// `base`, `overlay` or `finalizing`.
    // typed-selection: phase
    pub phase: crate::model::CowBuildPhase,
    pub files_done: usize,
    pub files_total: usize,
}

pub fn build_environment_with_options(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
) -> Result<CowBuildReport, AppError>
{
    return build_environment_with_options_and_progress(
        game_root,
        profile_name,
        options,
        None,
    );
}

pub fn build_environment_with_options_and_progress(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(CowBuildProgress)>,
) -> Result<CowBuildReport, AppError>
{
    let _packages = crate::planning::hold_packages();
    let _lock = acquire_run_lock(game_root)?;
    ensure_environment_preflight(game_root, profile_name, options.force)?;
    return build_environment_with_options_and_progress_locked(
        game_root,
        profile_name,
        options,
        progress,
        super::staged_build::ExistingEnvironment::Refuse,
    );
}

/// Refuse to build an environment from a profile a native run refuses. The
/// environment copies the same content, so a mod awaiting review, a library
/// that lost files or an unmet requirement is as wrong here. The preflight
/// logs its warnings, and forced, each blocker as the override it is.
///
/// A folder no loaded package knows is refused even then: nothing says where
/// its mods go, and the environment could not be launched.
pub(super) fn ensure_environment_preflight(game_root: &Path, profile_name: &str, force: ForceMode) -> Result<(), AppError>
{
    crate::game_launch::ensure_supported_install(game_root)?;
    let preflight = super::super::preflight_profile(game_root, profile_name, force)?;
    if preflight.is_blocked()
    {
        return Err(AppError::Usage(preflight.blocker_message()));
    }
    crate::planning::validate_deployment_plan(game_root, profile_name, true)?;
    return Ok(());
}
