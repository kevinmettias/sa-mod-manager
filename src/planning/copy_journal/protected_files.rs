//! Files a mod copy never materializes: the runtime layer, game saves and the manager's own state.

use super::{Path, OsStr, discover_install_at};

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
/// trainer ASI) and game saves (which belong in the user's save folder).
pub(super) fn protected_file_kind(file: &Path, dest: &Path, game_root: &Path) -> Option<ProtectedFileKind>
{
    // A package zipped from a whole game folder carries a `.sa-mod-manager`;
    // copied to the game root it replaced the manager's profiles, and could
    // overwrite the journal the run's own cleanup needs.
    if crate::reporting::is_in_state_directory(dest, game_root)
    {
        return Some(ProtectedFileKind::ManagerState);
    }
    if is_runtime_layer_file(file)
    {
        return Some(ProtectedFileKind::RuntimeLayer);
    }
    return if is_save_file(file, game_root) {
        Some(ProtectedFileKind::SaveData)
    } else {
        None
    };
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
    let name = name.to_ascii_lowercase();
    return crate::constants::loader_proxy_file_names()
        .iter()
        .any(|known| *known == name)
        || crate::constants::game_executable_names()
            .iter()
            .any(|known| *known == name);
}

/// Whether the adapter treats this file name as game save data, which belongs
/// in the user's save folder and is never materialized.
pub(crate) fn is_save_file(file: &Path, game_root: &Path) -> bool
{
    let Some(name) = file.file_name().and_then(OsStr::to_str) else
    {
        return false;
    };
    return discover_install_at(game_root)
        .is_some_and(|install| install.adapter.is_save_file_name(name));
}
