//! The telemetry summary: import and journal history aggregated per mod and as recent events, and its JSON export.

use super::{Path, fs, read_import_manifest, read_capped, read_run_outcome_for_journal, RUN_RESULT_LAUNCH_FAILED, file_name, unescape_value, RUN_RESULT_SUCCESS, PathBuf, state_directory, unix_now, Write, json_escape, AppError, RunOutcome};

mod history_scan;
mod json_export;

pub(super) use self::history_scan::load_import_telemetry;
pub(super) use self::history_scan::load_journal_telemetry;
pub(crate) use self::json_export::export_telemetry_summary;

#[derive(Clone, Default)]
pub(crate) struct TelemetrySummary
{
    pub(crate) imports: usize,
    pub(crate) journals: usize,
    pub(crate) run_journals: usize,
    pub(crate) failed_launches: usize,
    /// Runs in which the game started and then crashed or ended with an error.
    pub(crate) bad_ends: usize,
    pub(crate) install_journals: usize,
    pub(crate) copied_files: usize,
    pub(crate) new_files: usize,
    pub(crate) overwritten_files: usize,
    pub(crate) blocked_bootstrap: usize,
    pub(crate) missing_sources: usize,
    pub(crate) pending_cleanup: usize,
    pub(crate) recent_events: Vec<TelemetryEvent>,
    /// Every run in which the game started, the oldest first.
    pub(crate) runs: Vec<PlayedRun>,
    pub(crate) mod_history: Vec<ModTelemetry>,
}

#[derive(Clone)]
pub(crate) struct TelemetryEvent
{
    pub(crate) created_unix: u64,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) detail: String,
    /// How long a run lasted and how it ended, where that is known.
    pub(crate) outcome: Option<String>,
    /// The game did not start, or it ended with an error.
    pub(crate) has_failed: bool,
}

impl TelemetryEvent
{
    /// All that is known, beside the title.
    pub(crate) fn told(&self) -> String
    {
        return self.outcome.iter().chain([&self.detail]).map(String::as_str).collect::<Vec<_>>().join("  \u{b7}  ");
    }
}

/// A run of the game.
#[derive(Clone)]
pub(crate) struct PlayedRun
{
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    /// How long it lasted, in seconds. None where that was not recorded.
    pub(crate) lasted: Option<u64>,
    pub(crate) has_failed: bool,
    /// How it ended, in words.
    pub(crate) told: String,
    /// The game is played at this moment, and `lasted` is how long so far.
    pub(crate) is_now: bool,
}

#[derive(Clone, Default)]
pub(crate) struct ModTelemetry
{
    pub(crate) id: String,
    pub(crate) imports: usize,
    pub(crate) runs: usize,
    pub(crate) installs: usize,
    pub(crate) copied_files: usize,
    pub(crate) overwritten_files: usize,
    pub(crate) missing_sources: usize,
    pub(crate) blocked_bootstrap: usize,
    pub(crate) last_seen_unix: u64,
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
    summary.runs.sort_by_key(|run| return run.created_unix);
    summary.mod_history.sort_by(|left, right| {
        right.last_seen_unix
            .cmp(&left.last_seen_unix)
            .then_with(|| left.id.cmp(&right.id))
    });
    return Ok(summary);
}
