use crate::prelude::*;

mod policy;
mod root_discovery;
mod document_homes;
mod slot_scan;
mod snapshot;
mod snapshot_retention;
mod run_snapshot;
mod journal_observation;
mod plugin;
mod set_history;
mod set_progress;
mod default_save;

pub(crate) use self::policy::{SavePolicyOverrides, resolve_save_policy, set_profile_save_policy};
pub(crate) use self::plugin::snapshot_candidates_with_plugin;
pub(crate) use self::root_discovery::discover_save_root_for_rules;
use self::document_homes::DocumentHomes;
#[cfg(test)]
pub(crate) use self::document_homes::DocumentsAt;
pub(crate) use self::slot_scan::{SaveFile, scan_saves_for_rules};
use self::slot_scan::modified_unix;
pub(crate) use self::snapshot::{SaveSnapshot, SavesOf, SnapshotRequest, SnapshotScope, snapshot_saves, snapshot_saves_keeping};
pub(crate) use self::snapshot_retention::prune_save_snapshots;
pub(crate) use self::run_snapshot::RunSnapshot;
use self::snapshot_retention::{prune_snapshots, snapshot_recency};
pub(crate) use self::journal_observation::observe_saves_for_journal;
pub(crate) use self::set_history::{SetHistory, SetRevisionSaves, profile_set_history};
pub(crate) use self::set_progress::{LeftOutSave, ProgressAtSave, SaveReading, SetProgress, ShownSave, save_before};
pub(crate) use self::default_save::{
    DefaultSave, DefaultSaveOrigin, is_in_running_session, resolve_default_save, resolve_profile_default_save,
};

#[cfg(test)]
mod tests;
