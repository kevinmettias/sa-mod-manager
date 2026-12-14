//! The game run this session launched and the runs left awaiting cleanup.

use super::{PathBuf, RunLock, fmt};

/// The in-memory context of the run currently launched by this manager session.
/// Held so that when the game process exits we can record a full outcome (exit
/// code, duration, launch args) — detail that only exists while we own the child
/// handle and is lost across a manager restart.
pub(in crate::ui) struct ActiveRun
{
    pub(in crate::ui) journal: PathBuf,
    pub(in crate::ui) txid: String,
    pub(in crate::ui) profile: String,
    pub(in crate::ui) launch_args: Vec<String>,
    pub(in crate::ui) started_unix: u64,
    /// Held for the whole game session so no other prepare/cleanup can touch the
    /// game folder while this UI run is live.
    pub(in crate::ui) _run_lock: Option<RunLock>,
}

#[derive(Clone)]
pub(in crate::ui) struct PendingRunRecord
{
    pub(in crate::ui) journal: PathBuf,
    pub(in crate::ui) pid: Option<u32>,
    pub(in crate::ui) status: PendingRunStatus,
    pub(in crate::ui) detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum PendingRunStatus
{
    Running,
    Stale,
    Unknown,
    Invalid,
}

impl fmt::Display for PendingRunStatus
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            PendingRunStatus::Running => write!(f, "running"),
            PendingRunStatus::Stale => write!(f, "finished"),
            PendingRunStatus::Unknown => write!(f, "unknown"),
            PendingRunStatus::Invalid => write!(f, "invalid"),
        };
    }
}
