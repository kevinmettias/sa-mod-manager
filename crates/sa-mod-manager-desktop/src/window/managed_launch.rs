//! Managed environment and native launches: the request awaiting confirmation, its outcome and the off-thread receivers.

use super::{LaunchSaveSet, PathBuf, CowLaunchReport, AppError, SaveSessionEnd, VfsLaunchReport};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ManagedBackend
{
    Environment,
    Native,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct NativeLaunchSettings
{
    pub(crate) activate: bool,
    pub(crate) force: bool,
    pub(crate) variant: Option<String>,
}

/// A managed launch waiting on the user's decision about live saves changed
/// outside the manager, or about to start.
pub(crate) struct ManagedLaunchRequest
{
    pub(crate) backend: ManagedBackend,
    pub(crate) native: Option<NativeLaunchSettings>,
    pub(crate) profile: String,
    pub(crate) save_set: String,
    pub(crate) adapter: Option<String>,
    pub(crate) roots: Vec<(String, PathBuf)>,
    pub(crate) accept_external: bool,
    pub(crate) allow_cloud: bool,
    pub(crate) external_changes: Vec<String>,
    /// Non-blocking game-version/executable compatibility warnings.
    pub(crate) warnings: Vec<String>,
}

pub(crate) enum ManagedLaunchOutcome
{
    Environment(CowLaunchReport),
    Native
    {
        pid: u32,
        exit_code: Option<i32>,
    },
}

pub(crate) struct ManagedLaunchReport
{
    pub(crate) launch: Result<ManagedLaunchOutcome, AppError>,
    pub(crate) ended: Result<SaveSessionEnd, AppError>,
    pub(crate) warnings: Vec<String>,
}

/// Managed and VFS launches: a request awaiting confirmation, the off-thread
/// receivers, and the last managed-launch outcome shown in the status bar.
pub(crate) struct LaunchState
{
    /// A managed environment launch awaiting confirmation.
    pub(crate) pending_managed: Option<ManagedLaunchRequest>,
    /// A managed environment launch running off the UI thread.
    pub(crate) managed: Option<std::sync::mpsc::Receiver<Result<ManagedLaunchReport, AppError>>>,
    /// A VFS launch running off the UI thread (it blocks until the game exits).
    pub(crate) vfs: Option<std::sync::mpsc::Receiver<Result<VfsLaunchReport, AppError>>>,
    /// The save set the launch that runs was started with, when it was chosen
    /// for that launch alone.
    pub(crate) started_with: LaunchSaveSet,
    /// The most recent managed-launch outcome, for the status bar.
    pub(crate) last_outcome: Option<String>,
}
