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

pub use self::capture::create_state_backup;
pub use self::capture::{before_game_state_write, before_global_state_write};
use self::capture::{Pruning, create_state_backup_inner};
pub use self::listing::list_state_backups;
pub use self::verification::verify_state_backup;
use self::restore::RESTORING;
pub use self::restore::restore_state_backup;
pub use self::retention::{prune_state_backups, prune_orphan_state_backups};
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
pub enum StateWriteKind
{
    Routine,
    Destructive,
}

#[derive(Clone, Copy)]
pub enum StateBackupTarget<'a>
{
    Game(&'a Path),
    Global,
}

#[derive(Clone, Debug, Serialize)]
pub struct StateBackupEntry
{
    pub id: String,
    pub scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_root: Option<String>,
    pub reason: String,
    pub created_unix: u64,
    pub trigger: String,
    pub in_progress: bool,
    pub files: usize,
    pub bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct StateBackupVerifyReport
{
    pub id: String,
    pub ok: bool,
    pub missing: Vec<String>,
    pub corrupt: Vec<String>,
    pub in_progress: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct StateBackupRestoreReport
{
    pub id: String,
    pub restored: usize,
    pub removed: usize,
    pub pre_restore: String,
}

#[cfg(test)]
mod tests;
