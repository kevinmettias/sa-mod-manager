//! Files a mod copy never materializes: the runtime layer, game saves and the manager's own state.

use super::{AppError, Path, OsStr};

#[derive(Clone, Copy)]
pub(super) enum ProtectedFileKind
{
    RuntimeLayer,
    SaveData,
    /// A destination inside the manager's own state folder.
    ManagerState,
}

impl ProtectedFileKind
{
    pub(super) fn journal_prefix(self) -> &'static str
    {
        return match self
        {
            ProtectedFileKind::RuntimeLayer => "blocked_bootstrap",
            ProtectedFileKind::SaveData => "blocked_save",
            ProtectedFileKind::ManagerState => "blocked_state",
        };
    }

    pub(super) fn label(self) -> &'static str
    {
        return match self
        {
            ProtectedFileKind::RuntimeLayer => "runtime-layer",
            ProtectedFileKind::SaveData => "save",
            ProtectedFileKind::ManagerState => "manager-state",
        };
    }

    pub(super) fn remedy(self) -> &'static str
    {
        return match self
        {
            ProtectedFileKind::RuntimeLayer => "install the bootstrap explicitly",
            ProtectedFileKind::SaveData => {
                "restore or back it up through the save folder, not the game root"
            }
            ProtectedFileKind::ManagerState => {
                "the manager's own folder is never written by a mod; remove it from the package"
            }
        };
    }
}

/// Files that must never be materialized by an ordinary mod copy, whatever
/// install root they arrive through: the runtime layer (a loader DLL beside a
/// trainer ASI) and game saves (which belong in the user's save folder). A
/// file the game's save strategy cannot judge is an error, never a plain file.
pub(super) fn protected_file_kind(
    file: &Path,
    dest: &Path,
    game_root: &Path,
) -> Result<Option<ProtectedFileKind>, AppError>
{
    // A package zipped from a whole game folder carries a `.sa-mod-manager`;
    // copied to the game root it replaced the manager's profiles, and could
    // overwrite the journal the run's own cleanup needs.
    if crate::reporting::is_in_state_directory(dest, game_root)
    {
        return Ok(Some(ProtectedFileKind::ManagerState));
    }
    if is_runtime_layer_file(file)
    {
        return Ok(Some(ProtectedFileKind::RuntimeLayer));
    }
    return Ok(is_save_file(file, game_root)?.then_some(ProtectedFileKind::SaveData));
}

/// Whether a file is a loader proxy DLL or the game executable itself: a run
/// never copies one, so previews must not count it as installable content.
pub(crate) fn is_runtime_layer_file(file: &Path) -> bool
{
    return is_protected_runtime_file(file);
}

/// Runtime-layer files must never be materialized by an ordinary mod copy,
/// whatever install root they arrive through. A folder root can include files
/// no detector classified individually (a loader DLL beside a trainer ASI), so
/// this guard is the invariant; the planner's bootstrap roots are only the
/// coarse first line of defence.
pub(super) fn is_protected_runtime_file(file: &Path) -> bool
{
    let Some(name) = file.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    return crate::declared_names::is_runtime_layer_name(name);
}

/// Whether the adapter treats this file name as game save data, which belongs
/// in the user's save folder and is never materialized. A save strategy that
/// cannot say refuses whatever asked.
pub(crate) fn is_save_file(file: &Path, game_root: &Path) -> Result<bool, AppError>
{
    let Some(name) = file.file_name().and_then(OsStr::to_str) else
    {
        return Ok(false);
    };
    return crate::planning::save_names::is_save_name(game_root, name);
}
