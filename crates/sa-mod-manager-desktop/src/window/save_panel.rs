//! The Saves panel state, the per-launch save-set choice and the first-use vault decision.

use super::{BTreeMap, PathBuf, SaveLabel, SaveSession, SaveSetSummary, SaveSetIndex, SaveSetDiff, ResolvedSavePolicy, SaveFile, SaveSnapshotSummary, Instant};
use crate::workspace::{SaveHistory, SetHistory};

/// Which save set the next environment or VFS launch uses. This is a per-run
/// choice; it never rewrites the profile binding.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum LaunchSaveSet
{
    /// Bound set, else the profile's default vault (first use prompts).
    #[default]
    Default,
    /// Launch without a managed save session.
    Shared,
    /// Use this set for this launch only.
    Named(String),
}

/// Which launch asked for the first-use vault decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VaultBackend
{
    Environment,
    Vfs,
}

/// A first-use decision: a profile with no bound set is about to get its
/// default vault, and the user chooses whether it inherits the live saves once
/// or starts empty.
pub(crate) struct PendingVaultChoice
{
    pub(crate) profile: String,
    pub(crate) save_set: String,
    pub(crate) adapter: Option<String>,
    pub(crate) roots: Vec<(String, PathBuf)>,
    pub(crate) backend: VaultBackend,
}

/// Everything the Saves panel and save-set launch path hold: the set chosen for
/// the next run, recent sessions and sets, the revision/diff views, the live
/// save policy and discovered save files and snapshots, and the per-frame
/// preference-save clock.
pub(crate) struct SavePanelState
{
    /// Save set chosen for the next environment/VFS launch (per run).
    pub(crate) launch: LaunchSaveSet,
    /// Recent save sessions and sets for the Health tab.
    pub(crate) sessions: Vec<SaveSession>,
    pub(crate) sets: Vec<SaveSetSummary>,
    /// The revision list shown when a set's Revisions button is used.
    pub(crate) detail: Option<SaveSetIndex>,
    pub(crate) diff_from: Option<String>,
    pub(crate) diff_to: Option<String>,
    pub(crate) diff_report: Option<SaveSetDiff>,
    /// The state of the open set that a file of another tool is noted beside.
    pub(crate) linked_state: Option<String>,
    pub(crate) sessions_checked: bool,
    /// Save policy and discovered slots for the Saves tab.
    pub(crate) policy: Option<ResolvedSavePolicy>,
    /// The game folder and the profile that it is of.
    pub(crate) policy_of: Option<[String; 2]>,
    pub(crate) files: Vec<SaveFile>,
    /// Why the save folder could not be listed; `files` is empty then too.
    pub(crate) files_error: Option<String>,
    /// The saves of the selected profile's save set; `None` inside when it
    /// plays the ones in the game's folder.
    pub(crate) set: Option<Result<Option<SetHistory>, String>>,
    /// Every save the selected profile had, from its set or from the folder and
    /// its backups.
    pub(crate) history: Option<SaveHistory>,
    pub(crate) snapshots: Vec<SaveSnapshotSummary>,
    /// The save made last in each snapshot, by the snapshot's id.
    pub(crate) snapshot_saves: BTreeMap<String, SaveFile>,
    /// Allow `saves restore` to replace a save newer than the snapshot.
    pub(crate) force_restore: bool,
    pub(crate) provenance: Vec<serde_json::Value>,
    /// The save the Completion and Map panels follow, or why there is none.
    pub(crate) newest: Option<Result<SaveLabel, String>>,
    pub(crate) last_pref_save: Instant,
}
