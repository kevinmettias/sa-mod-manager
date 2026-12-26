//! The save-session journal record: the session, the game it was bound to, the revisions it recorded and the durable states it moves through.

use super::{Serialize, Deserialize, SaveSessionRoot, SaveSessionDiff, AppError};

/// A managed save session is the journal of a vault deployment. It is written
/// before live saves are touched, so an interrupted session is recoverable.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveSession
{
    pub(crate) version: u32,
    pub(crate) session_id: String,
    /// `prepared`, `materialized`, `restored`, `restore-failed`, `finalized`.
    pub(crate) state: String,
    pub(crate) save_set: String,
    pub(crate) revision: String,
    pub(crate) profile: String,
    /// The game install and process this session ran.
    #[serde(flatten)]
    pub(crate) game: SessionGame,
    /// The revisions this session was launched from and produced.
    #[serde(flatten)]
    pub(crate) revisions: SessionRevisions,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) adapter: Option<String>,
    /// `environment`, `native`, or another backend name.
    pub(crate) backend: String,
    pub(crate) roots: Vec<SaveSessionRoot>,
    pub(crate) started_unix: u64,
    pub(crate) updated_unix: u64,
    /// A cloud-synced save path (for example OneDrive) was detected.
    pub(crate) cloud_sync: bool,
    /// Live changes found before materializing and accepted by the caller.
    pub(crate) external_changes: Vec<String>,
    /// What the captured progress changed relative to the launched revision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) result_diff: Option<SaveSessionDiff>,
    /// The revision id recorded before capturing, so a crash between the
    /// revision write and this journal's result update adopts that revision on
    /// recovery instead of creating a duplicate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) pending_capture_id: Option<String>,
    /// The manager process that began the session and is to end it. With the
    /// game's process, it tells a session still in progress from one whose
    /// launch was killed before it could end it (Steam's Stop, a closed
    /// prompt), which the next launch then recovers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) owner_pid: Option<u32>,
    /// Creation timestamp of the owner process, so a recycled PID is not
    /// mistaken for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) owner_pid_start: Option<u64>,
    /// Whether the save folder held this set's line when the session began:
    /// the saves the set last left there (or another set's, which that set
    /// keeps), or this line's progress made outside a session. Such a session
    /// leaves its saves in place when it ends. Otherwise the folder held saves
    /// no set owns, and they are put back. Journals written before this was
    /// recorded read as `false`: their saves are put back, as then.
    #[serde(default)]
    pub(crate) live_owned: bool,
    /// Beginning or ending the session failed part way. The process that began
    /// it has given it up, though it may still run: the next launch recovers
    /// the session, also one from that very process.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) given_up: bool,
    /// Recovery could not do anything yet: the save folder cannot be reached,
    /// or another session uses it. Every launch tries again, and the session
    /// does not stop launches that use another folder.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) waiting: bool,
    pub(crate) notes: Vec<String>,
}

/// The game install and process a save session was bound to. The process is
/// recorded as soon as it is known; recovery refuses to touch saves while it is
/// still running.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SessionGame
{
    #[serde(rename = "game_root")]
    pub(crate) root: String,
    /// The canonical game variant (for example `sa-1.0-us`), when known.
    #[serde(rename = "game_variant", skip_serializing_if = "Option::is_none")]
    pub(crate) variant: Option<String>,
    #[serde(rename = "game_pid", skip_serializing_if = "Option::is_none")]
    pub(crate) pid: Option<u32>,
    /// Creation timestamp of the launched process, so a recycled PID is not
    /// mistaken for the game during finalization or recovery.
    #[serde(rename = "game_pid_start", skip_serializing_if = "Option::is_none")]
    pub(crate) pid_start: Option<u64>,
    /// The file name of the program the launch started (`SR2_pc.exe`,
    /// `PlayGTAIV.exe`), read while it ran. It decides how long the end of the
    /// run waits for a game the program may have handed off to.
    #[serde(rename = "game_program", skip_serializing_if = "Option::is_none")]
    pub(crate) program: Option<String>,
    /// The launched game's exit code, recorded when the process is waited on.
    #[serde(rename = "game_exit_code", skip_serializing_if = "Option::is_none")]
    pub(crate) exit_code: Option<i64>,
}

/// The provenance fingerprints a save session records: the profile it was
/// launched from, the executable it ran, the configuration it honoured, and the
/// revision it produced.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct SessionRevisions
{
    /// The profile's manifest hash at session start.
    #[serde(default, rename = "profile_revision", skip_serializing_if = "Option::is_none")]
    pub(crate) profile: Option<String>,
    /// The recorded executable fingerprint/build at session start, when known.
    #[serde(default, rename = "executable_revision", skip_serializing_if = "Option::is_none")]
    pub(crate) executable: Option<String>,
    /// A hash of the profile file and every member's mod config (options,
    /// patches, review and install roots), not just membership.
    #[serde(default, rename = "configuration_revision", skip_serializing_if = "Option::is_none")]
    pub(crate) configuration: Option<String>,
    #[serde(default, rename = "result_revision", skip_serializing_if = "Option::is_none")]
    pub(crate) result: Option<String>,
}

/// The durable states a save-session journal can hold. `Restored` exists for
/// journals written by older builds; new sessions use `Captured` then
/// `Restoring`. Parsing keeps the vocabulary in one place instead of scattered
/// string comparisons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SessionState
{
    Prepared,
    Materialized,
    Captured,
    Restoring,
    RestoreFailed,
    Restored,
    Finalized,
}

impl SessionState
{
    pub(super) fn parse(value: &str) -> Option<Self>
    {
        // dispatch-table: allow: persisted save session state vocabulary
        return match value
        {
            "prepared" => Some(Self::Prepared),
            "materialized" => Some(Self::Materialized),
            "captured" => Some(Self::Captured),
            "restoring" => Some(Self::Restoring),
            "restore-failed" => Some(Self::RestoreFailed),
            "restored" => Some(Self::Restored),
            "finalized" => Some(Self::Finalized),
            _ => None,
        };
    }

    pub(super) fn as_str(self) -> &'static str
    {
        return match self
        {
            Self::Prepared => "prepared",
            Self::Materialized => "materialized",
            Self::Captured => "captured",
            Self::Restoring => "restoring",
            Self::RestoreFailed => "restore-failed",
            Self::Restored => "restored",
            Self::Finalized => "finalized",
        };
    }
}

impl SessionState
{
    /// `finalized` is terminal; every other forward transition is allowed, so
    /// recovery can retry a restore or finish a capture without a second state
    /// table to keep in sync.
    pub(super) fn can_transition_to(self, next: Self) -> bool
    {
        return self != Self::Finalized || next == Self::Finalized;
    }
}

impl SaveSession
{
    pub(crate) fn is_finalized(&self) -> bool
    {
        return self.session_state() == Some(SessionState::Finalized);
    }

        /// Move to `next`, refusing to leave the terminal state.
    pub(super) fn transition(&mut self, next: SessionState) -> Result<(), AppError>
    {
        if let Some(current) = self.session_state()
            && !current.can_transition_to(next)
        {
            return Err(AppError::Tool(format!(
                "invalid save-session transition {} -> {}",
                current.as_str(),
                next.as_str()
            )));
        }
        self.state = next.as_str().to_string();
        return Ok(());
    }

    pub(super) fn session_state(&self) -> Option<SessionState>
    {
        return SessionState::parse(&self.state);
    }
}
