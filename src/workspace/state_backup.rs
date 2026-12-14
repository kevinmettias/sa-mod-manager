//! Verified snapshots of manager control state.
//!
//! Large content keeps its existing recovery paths (run journals and
//! `backup-store`, trash, environments, update versions and save sessions).
//! This module protects the small authoritative files those paths assume are
//! intact: profiles, mod configs, active-profile, settings, registries and
//! metadata.
use crate::prelude::*;

mod capture;
mod listing;
mod verification;
mod restore;
mod retention;
mod file_plan;
mod exclusions;
mod global_files;
mod layout;
mod manifest;

pub(crate) use self::capture::{before_game_state_write, before_global_state_write, create_state_backup};
use self::capture::{Pruning, create_state_backup_inner};
pub(crate) use self::listing::list_state_backups;
pub(crate) use self::verification::verify_state_backup;
use self::restore::RESTORING;
pub(crate) use self::restore::restore_state_backup;
pub(crate) use self::retention::{prune_state_backups, prune_orphan_state_backups};
use self::file_plan::{PlannedFile, plan_files};
use self::exclusions::{is_blocked_directory, is_blocked_file};
use self::global_files::{global_paths, global_state_base, is_steam_account_record_name};
use self::layout::{scope_root, state_backup_base, object_store, snapshot_directory, scope_key, game_root_string};
use self::manifest::{
    MANIFEST_VERSION,
    StateBackupFile,
    StateBackupManifest,
    write_manifest,
    latest_complete_manifest,
    entry_from_manifest,
    read_manifest,
};

/// How a write is classified for the `destructive-only` snapshot setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StateWriteKind
{
    Routine,
    Destructive,
}

#[derive(Clone, Copy)]
pub(crate) enum StateBackupTarget<'a>
{
    Game(&'a Path),
    Global,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StateBackupEntry
{
    pub(crate) id: String,
    pub(crate) scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_root: Option<String>,
    pub(crate) reason: String,
    pub(crate) created_unix: u64,
    pub(crate) trigger: String,
    pub(crate) in_progress: bool,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StateBackupVerifyReport
{
    pub(crate) id: String,
    pub(crate) ok: bool,
    pub(crate) missing: Vec<String>,
    pub(crate) corrupt: Vec<String>,
    pub(crate) in_progress: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StateBackupRestoreReport
{
    pub(crate) id: String,
    pub(crate) restored: usize,
    pub(crate) removed: usize,
    pub(crate) pre_restore: String,
}

#[cfg(test)]
mod tests;
