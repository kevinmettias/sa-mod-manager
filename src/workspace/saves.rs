use crate::prelude::*;

mod policy;
mod root_discovery;
mod document_homes;
mod slot_scan;
mod snapshot;
mod snapshot_retention;
mod journal_observation;

pub(crate) use self::policy::{SavePolicyOverrides, resolve_save_policy, set_profile_save_policy};
pub(crate) use self::root_discovery::{discover_save_root_for_adapter, discover_save_root_for_policy, discover_save_root_for_rules, discover_save_root_for_variant};
use self::document_homes::DocumentHomes;
pub(crate) use self::slot_scan::{SaveFile, is_save_file_name, scan_saves_for_adapter, scan_saves_for_rules};
use self::slot_scan::modified_unix;
pub(crate) use self::snapshot::{SaveSnapshot, SnapshotRequest, SnapshotScope, snapshot_saves, snapshot_saves_keeping};
pub(crate) use self::snapshot_retention::prune_save_snapshots;
use self::snapshot_retention::{prune_snapshots, snapshot_recency};
pub(crate) use self::journal_observation::observe_saves_for_journal;

#[cfg(test)]
mod tests;
