mod profile_lookup;
mod archive_ranking;
mod snapshot_listing;
mod snapshot_restore;
mod provenance_log;
mod snapshot_candidates;

pub(crate) use self::profile_lookup::{SaveProfileRecord, profile_for_save};
pub(crate) use self::archive_ranking::{SaveReconstruction, reconstruct_save};
pub(crate) use self::snapshot_listing::{SaveSnapshotSummary, list_save_snapshots};
pub(crate) use self::snapshot_restore::restore_save_snapshot;
pub(crate) use self::provenance_log::{
    append_jsonl, provenance_path, record_current_saves, restore_history, save_history,
};
#[cfg(test)]
pub(crate) use self::snapshot_candidates::snapshot_candidates_for_adapter;
pub(crate) use self::snapshot_candidates::snapshot_candidates_for_rules;

#[cfg(test)]
mod restore_history_tests;
