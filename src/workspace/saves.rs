use crate::prelude::*;

mod policy;
mod root_discovery;
mod document_homes;
mod slot_scan;
mod snapshot;
mod snapshot_retention;
mod journal_observation;
mod plugin;
mod default_save;

pub(crate) use self::policy::{SavePolicyOverrides, resolve_save_policy, set_profile_save_policy};
pub(crate) use self::plugin::{
    SaveRootCandidate, match_save_name_with_plugin, scan_saves_with_plugin,
    save_spec_matches_file_name, select_save_root_with_plugin, snapshot_candidates_with_plugin,
};
pub(crate) use self::root_discovery::{discover_save_root_for_policy, discover_save_root_for_rules};
use self::document_homes::DocumentHomes;
pub(crate) use self::slot_scan::{SaveFile, scan_saves_for_rules};
use self::slot_scan::modified_unix;
pub(crate) use self::snapshot::{SaveSnapshot, SnapshotRequest, SnapshotScope, snapshot_saves, snapshot_saves_keeping};
pub(crate) use self::snapshot_retention::prune_save_snapshots;
use self::snapshot_retention::{prune_snapshots, snapshot_recency};
pub(crate) use self::journal_observation::observe_saves_for_journal;
pub(crate) use self::default_save::{DefaultSave, DefaultSaveOrigin, resolve_default_save};

#[cfg(test)]
mod tests;
