//! Update-check settings and results: policy choices, the review plan, apply progress and rollback batches.

use super::{UpdatePlan, UpdateApplyProgress, BTreeMap, UpdateCheckItem, UpdateBatch, Instant};

/// Update-check settings and results: the editable policy choices, the review
/// modal's built plan, the live apply progress, the per-mod check status, and
/// the rollback batches.
pub(in crate::ui) struct UpdatePanelState
{
    /// A built update plan awaiting the review modal's Apply.
    pub(in crate::ui) plan: Option<UpdatePlan>,
    pub(in crate::ui) plan_title: String,
    /// Captured versions to keep per mod when pruning update state.
    pub(in crate::ui) keep_versions: usize,
    /// Editable update-check settings; written to the user config and applied on
    /// the next manager start.
    pub(in crate::ui) scope: String,
    pub(in crate::ui) on_start: bool,
    pub(in crate::ui) interval_minutes: u64,
    pub(in crate::ui) stop_on_error: bool,
    /// Live download/import progress for an update apply running in the worker.
    // this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
    pub(in crate::ui) progress: Option<std::sync::Arc<std::sync::Mutex<Option<UpdateApplyProgress>>>>,
    /// The last check result per mod, for the Health tab's library-wide view.
    pub(in crate::ui) status: Option<BTreeMap<String, UpdateCheckItem>>,
    /// The newest update batch, offered as a one-click rollback.
    pub(in crate::ui) last_batch: Option<UpdateBatch>,
    /// Recent batches, newest first, for per-batch rollback.
    pub(in crate::ui) batches: Vec<UpdateBatch>,
    /// When the last update check was started, for the configured interval.
    pub(in crate::ui) last_check: Option<Instant>,
    pub(in crate::ui) auto_check_started: bool,
}
