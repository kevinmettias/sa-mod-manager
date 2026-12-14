//! The telemetry summary: import and journal history aggregated per mod and as recent events, and its JSON export.

use super::{Path, fs, read_import_manifest, read_capped, read_run_outcome_for_journal, RUN_RESULT_LAUNCH_FAILED, file_name, unescape_value, RUN_RESULT_SUCCESS, PathBuf, state_directory, unix_now, Write, json_escape, AppError, RunOutcome};

mod history_scan;
mod json_export;

pub(super) use self::history_scan::load_import_telemetry;
pub(super) use self::history_scan::load_journal_telemetry;
pub(in crate::ui) use self::json_export::export_telemetry_summary;

#[derive(Clone, Default)]
pub(in crate::ui) struct TelemetrySummary
{
    pub(in crate::ui) imports: usize,
    pub(in crate::ui) journals: usize,
    pub(in crate::ui) run_journals: usize,
    pub(in crate::ui) failed_launches: usize,
    pub(in crate::ui) install_journals: usize,
    pub(in crate::ui) copied_files: usize,
    pub(in crate::ui) new_files: usize,
    pub(in crate::ui) overwritten_files: usize,
    pub(in crate::ui) blocked_bootstrap: usize,
    pub(in crate::ui) missing_sources: usize,
    pub(in crate::ui) pending_cleanup: usize,
    pub(in crate::ui) recent_events: Vec<TelemetryEvent>,
    pub(in crate::ui) mod_history: Vec<ModTelemetry>,
}

#[derive(Clone)]
pub(in crate::ui) struct TelemetryEvent
{
    pub(in crate::ui) created_unix: u64,
    pub(in crate::ui) kind: String,
    pub(in crate::ui) title: String,
    pub(in crate::ui) detail: String,
}

#[derive(Clone, Default)]
pub(in crate::ui) struct ModTelemetry
{
    pub(in crate::ui) id: String,
    pub(in crate::ui) imports: usize,
    pub(in crate::ui) runs: usize,
    pub(in crate::ui) installs: usize,
    pub(in crate::ui) copied_files: usize,
    pub(in crate::ui) overwritten_files: usize,
    pub(in crate::ui) missing_sources: usize,
    pub(in crate::ui) blocked_bootstrap: usize,
    pub(in crate::ui) last_seen_unix: u64,
}

pub(super) const EVENT_HISTORY_LIMIT: usize = 200;

pub(super) fn load_telemetry_summary(
    game_root: &Path,
    pending_cleanup: usize,
) -> Result<TelemetrySummary, AppError>
{
    let state_root = state_directory(game_root);
    let mut summary = TelemetrySummary {
        pending_cleanup,
        ..TelemetrySummary::default()
    };
    load_import_telemetry(&state_root, &mut summary)?;
    load_journal_telemetry(&state_root, &mut summary)?;
    summary.recent_events.sort_by(|left, right| {
        right.created_unix
            .cmp(&left.created_unix)
            .then_with(|| left.title.cmp(&right.title))
    });
    summary.recent_events.truncate(EVENT_HISTORY_LIMIT);
    summary.mod_history.sort_by(|left, right| {
        right.last_seen_unix
            .cmp(&left.last_seen_unix)
            .then_with(|| left.id.cmp(&right.id))
    });
    return Ok(summary);
}
