//! Managed environment and native launches: the request awaiting confirmation, its outcome and the off-thread receivers.

use super::{PathBuf, CowLaunchReport, AppError, SaveSessionEnd, VfsLaunchReport};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ManagedBackend
{
    Environment,
    Native,
}

#[derive(Clone, Debug, Default)]
pub(in crate::ui) struct NativeLaunchSettings
{
    pub(in crate::ui) activate: bool,
    pub(in crate::ui) force: bool,
    pub(in crate::ui) variant: Option<String>,
}

/// A managed launch waiting on the user's decision about live saves changed
/// outside the manager, or about to start.
pub(in crate::ui) struct ManagedLaunchRequest
{
    pub(in crate::ui) backend: ManagedBackend,
    pub(in crate::ui) native: Option<NativeLaunchSettings>,
    pub(in crate::ui) profile: String,
    pub(in crate::ui) save_set: String,
    pub(in crate::ui) adapter: Option<String>,
    pub(in crate::ui) roots: Vec<(String, PathBuf)>,
    pub(in crate::ui) accept_external: bool,
    pub(in crate::ui) allow_cloud: bool,
    pub(in crate::ui) external_changes: Vec<String>,
    /// Non-blocking game-version/executable compatibility warnings.
    pub(in crate::ui) warnings: Vec<String>,
}

pub(in crate::ui) enum ManagedLaunchOutcome
{
    Environment(CowLaunchReport),
    Native
    {
        pid: u32,
        exit_code: Option<i32>,
    },
}

pub(in crate::ui) struct ManagedLaunchReport
{
    pub(in crate::ui) launch: Result<ManagedLaunchOutcome, AppError>,
    pub(in crate::ui) ended: Result<SaveSessionEnd, AppError>,
    pub(in crate::ui) warnings: Vec<String>,
}

/// Managed and VFS launches: a request awaiting confirmation, the off-thread
/// receivers, and the last managed-launch outcome shown in the status bar.
pub(in crate::ui) struct LaunchState
{
    /// A managed environment launch awaiting confirmation.
    pub(in crate::ui) pending_managed: Option<ManagedLaunchRequest>,
    /// A managed environment launch running off the UI thread.
    pub(in crate::ui) managed: Option<std::sync::mpsc::Receiver<Result<ManagedLaunchReport, AppError>>>,
    /// A VFS launch running off the UI thread (it blocks until the game exits).
    pub(in crate::ui) vfs: Option<std::sync::mpsc::Receiver<Result<VfsLaunchReport, AppError>>>,
    /// The most recent managed-launch outcome, for the status bar.
    pub(in crate::ui) last_outcome: Option<String>,
}
