//! Where each target's snapshots and content objects live on disk, and how a target is named there.

use crate::platform::user_folders::are_the_persons_folders_in_use;
use super::super::content_identity::sha256_bytes;
use super::{StateBackupTarget, PathBuf, env, Path};

/// A backup listing names at most this many example files per issue.
pub(super) const EVIDENCE_SAMPLE_LIMIT: usize = 16;

pub(super) fn scope_root(target: StateBackupTarget<'_>) -> PathBuf
{
    let base = state_backup_base();
    return match target
    {
        StateBackupTarget::Game(game_root) => base.join("games").join(game_root_key(game_root)),
        StateBackupTarget::Global => base.join("global"),
    };
}

pub(super) fn state_backup_base() -> PathBuf
{
    if let Ok(value) = env::var("SA_MOD_MANAGER_STATE_BACKUP_ROOT")
        && !value.trim().is_empty()
    {
        return PathBuf::from(value);
    }
    if !are_the_persons_folders_in_use()
    {
        // Unit tests create throwaway game roots constantly; never write their
        // snapshots into the user's real backup store, and leave no folder
        // behind once the process exits.
        let root = env::temp_dir().join(format!(
            "samm-state-backups-unit-{}",
            std::process::id()
        ));
        #[cfg(any(test, feature = "test-support"))]
        crate::test_support::remove_at_exit(&root);
        return root;
    }
    return env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("sa-mod-manager")
        .join("state-backups");
}

pub(super) fn game_root_key(game_root: &Path) -> String
{
    let canonical = game_root
        .canonicalize()
        .unwrap_or_else(|_| game_root.to_path_buf());
    let hash = sha256_bytes(
        canonical
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase()
            .as_bytes(),
    );
    return hash
        .trim_start_matches("sha256:")
        .chars()
        .take(EVIDENCE_SAMPLE_LIMIT)
        .collect();
}

pub(super) fn object_store(target: StateBackupTarget<'_>) -> super::super::ContentStore
{
    return super::super::ContentStore::with_hex_names(scope_root(target).join("objects"));
}

pub(super) fn snapshot_directory(target: StateBackupTarget<'_>, id: &str) -> PathBuf
{
    return scope_root(target).join(id);
}

pub(super) fn scope_key(target: StateBackupTarget<'_>) -> &'static str
{
    return match target
    {
        StateBackupTarget::Game(_) => "game",
        StateBackupTarget::Global => "global",
    };
}

pub(super) fn game_root_string(target: StateBackupTarget<'_>) -> Option<String>
{
    return match target
    {
        StateBackupTarget::Game(game_root) => {
            Some(game_root.display().to_string())
        }
        StateBackupTarget::Global => None,
    };
}
