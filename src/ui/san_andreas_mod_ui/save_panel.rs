//! The Saves panel state, the per-launch save-set choice and the first-use vault decision.

use super::{PathBuf, SaveLabel, SaveSession, SaveSetSummary, SaveSetIndex, SaveSetDiff, ResolvedSavePolicy, SaveFile, SaveSnapshotSummary, Instant};
use crate::workspace::SetHistory;

/// Which save set the next environment or VFS launch uses. This is a per-run
/// choice; it never rewrites the profile binding.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum LaunchSaveSet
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
pub(in crate::ui) enum VaultBackend
{
    Environment,
    Vfs,
}

/// A first-use decision: a profile with no bound set is about to get its
/// default vault, and the user chooses whether it inherits the live saves once
/// or starts empty.
pub(in crate::ui) struct PendingVaultChoice
{
    pub(in crate::ui) profile: String,
    pub(in crate::ui) save_set: String,
    pub(in crate::ui) adapter: Option<String>,
    pub(in crate::ui) roots: Vec<(String, PathBuf)>,
    pub(in crate::ui) backend: VaultBackend,
}

/// Everything the Saves panel and save-set launch path hold: the set chosen for
/// the next run, recent sessions and sets, the revision/diff views, the live
/// save policy and discovered save files and snapshots, and the per-frame
/// preference-save clock.
pub(in crate::ui) struct SavePanelState
{
    /// Save set chosen for the next environment/VFS launch (per run).
    pub(in crate::ui) launch: LaunchSaveSet,
    /// Recent save sessions and sets for the Health tab.
    pub(in crate::ui) sessions: Vec<SaveSession>,
    pub(in crate::ui) sets: Vec<SaveSetSummary>,
    /// The revision list shown when a set's Revisions button is used.
    pub(in crate::ui) detail: Option<SaveSetIndex>,
    pub(in crate::ui) diff_from: Option<String>,
    pub(in crate::ui) diff_to: Option<String>,
    pub(in crate::ui) diff_report: Option<SaveSetDiff>,
    pub(in crate::ui) sessions_checked: bool,
    /// Save policy and discovered slots for the Saves tab.
    pub(in crate::ui) policy: Option<ResolvedSavePolicy>,
    pub(in crate::ui) files: Vec<SaveFile>,
    /// Why the save folder could not be listed; `files` is empty then too.
    pub(in crate::ui) files_error: Option<String>,
    /// The saves of the selected profile's save set; `None` inside when it
    /// plays the ones in the game's folder.
    pub(in crate::ui) set: Option<Result<Option<SetHistory>, String>>,
    pub(in crate::ui) snapshots: Vec<SaveSnapshotSummary>,
    /// Allow `saves restore` to replace a save newer than the snapshot.
    pub(in crate::ui) force_restore: bool,
    pub(in crate::ui) provenance: Vec<serde_json::Value>,
    /// The save the Completion and Map panels follow, or why there is none.
    pub(in crate::ui) newest: Option<Result<SaveLabel, String>>,
    pub(in crate::ui) last_pref_save: Instant,
}
