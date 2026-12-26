//! The per-file judgment a run preview, an environment build and a VFS mount plan share: what a run does with one file of an install root, and where it lands.

use super::{AppError, PathBuf, Path, RootShape, install_root_relative, install_root_destination, is_runtime_layer_file, is_save_file, should_skip_file, has_destination_winner_allowance, CopyPolicy};

/// What a run does with `file` of the checked root, and where it would land.
/// The one judgment the run preview, an environment build and a VFS mount
/// plan share, so none of them deploys what a run holds back.
pub(crate) struct RunFileRoute
{
    pub(crate) decision: RunFileDecision,
    pub(crate) destination: PathBuf,
}

/// What a run does with one file. An error means the game's save strategy
/// could not say whether it is a save, which no engine may pass over.
pub(crate) fn run_file_decision(check: &RunFileCheck<'_>, file: &Path) -> Result<RunFileRoute, AppError>
{
    let shape = if check.single_file { RootShape::SingleFile } else { RootShape::Tree };
    let relative = install_root_relative(file, check.source, shape);
    let destination = install_root_destination(file, check.source, &check.game_root.join(check.target_relative), shape);
    let decision = if crate::reporting::is_in_state_directory(&destination, check.game_root)
    {
        RunFileDecision::ManagerState
    }
    else if is_runtime_layer_file(file) && !check.include_runtime
    {
        RunFileDecision::Runtime
    }
    else if is_save_file(file, check.game_root)?
    {
        RunFileDecision::Save
    }
    else if is_paths_equal_ignore_case(file, &destination)
    {
        RunFileDecision::InPlace
    }
    // Skip patterns name where the run places a file.
    else if should_skip_file(check.policy.skip, &check.target_relative.join(&relative))
    {
        RunFileDecision::Skipped
    }
    else if !has_destination_winner_allowance(check.policy, &destination, check.game_root)
    {
        RunFileDecision::Suppressed
    }
    else
    {
        RunFileDecision::Copy
    };
    return Ok(RunFileRoute { decision, destination });
}

/// What a run does with one file of an install root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunFileDecision
{
    /// Copied into the game folder.
    Copy,
    /// Lands in the manager's own state folder, which no mod writes.
    ManagerState,
    /// A loader proxy DLL or game executable: installed only through the
    /// reviewed bootstrap flow (an environment build includes it).
    Runtime,
    /// Save data, which belongs in the user's save folder.
    Save,
    /// The source already is the destination (an adopted identity root).
    InPlace,
    /// Held back by the profile's `skip_files`.
    Skipped,
    /// Another mod's `winners` claim takes the destination.
    Suppressed,
}

/// One install root's files, judged under a profile's rules.
pub(crate) struct RunFileCheck<'a>
{
    pub(crate) policy: &'a CopyPolicy<'a>,
    pub(crate) game_root: &'a Path,
    pub(crate) source: &'a Path,
    /// The root's target, relative to the game root.
    pub(crate) target_relative: &'a Path,
    pub(crate) single_file: bool,
    pub(crate) include_runtime: bool,
}

pub(super) fn is_paths_equal_ignore_case(left: &Path, right: &Path) -> bool
{
    let left = left.to_string_lossy().replace('\\', "/");
    let right = right.to_string_lossy().replace('\\', "/");
    return left.eq_ignore_ascii_case(&right);
}
