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
mod save_place;
mod save_history;
mod play_pace;
mod session_progress;
mod history_progress;
mod history_readings;
mod default_save;

pub use self::policy::{SavePolicyOverrides, resolve_save_policy, set_profile_save_policy};
pub(crate) use self::plugin::snapshot_candidates_with_plugin;
pub use self::root_discovery::discover_save_root_for_rules;
use self::document_homes::DocumentHomes;
#[cfg(any(test, feature = "test-support"))]
pub(crate) use self::document_homes::DocumentsAt;
pub use self::slot_scan::scan_saves_for_rules;
pub use self::slot_scan::SaveFile;
use self::slot_scan::modified_unix;
pub use self::snapshot::snapshot_saves;
pub(crate) use self::snapshot::{
    SaveSnapshot, SavesOf, SnapshotRequest, SnapshotScope, snapshot_saves_keeping,
};
pub use self::snapshot_retention::prune_save_snapshots;
pub use self::run_snapshot::RunSnapshot;
use self::snapshot_retention::{prune_snapshots, snapshot_recency};
pub use self::journal_observation::observe_saves_for_journal;
pub use self::set_history::{SetHistory, SetRevisionSaves, profile_set_history};
pub use self::history_readings::HistoryReadings;
pub use self::history_progress::{HistoryProgress, LeftOutSave, ProgressAtSave, SaveReading, ShownSave, save_before, save_before_a_change};
pub use self::play_pace::{PlayPace, seconds_for_one};
pub use self::session_progress::{PlayTime, SessionProgress, progress_by_session};
pub use self::save_history::{HistorySource, KeptSave, SaveHistory, play_history, play_history_with};
pub use self::save_place::SavePlace;
pub use self::default_save::{DefaultSave, DefaultSaveOrigin, is_in_running_session, resolve_default_save};
pub use self::default_save::{order_newest_first, resolve_profile_default_save};

#[cfg(test)]
mod tests;
