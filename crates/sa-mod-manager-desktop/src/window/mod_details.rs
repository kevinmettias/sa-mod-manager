//! What the sheet of a mod holds: the page it shows, what is typed into it, and what was gathered when it opened.

use super::{PathBuf, BTreeMap, ProviderDifference, ManualStepTarget, ModVersionEntry};

/// The active tab of the per-mod info window (MO2's Mod Info dialog).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ModDetailsTab
{
    /// Hosted/local name, author, summary, description and thumbnail.
    #[default]
    Overview,
    Files,
    Conflicts,
    Roots,
    /// Captured rollback versions of this mod's library source.
    Versions,
    /// External-tool steps: files the manager will not copy (OpenIV and
    /// friends), with their choice group and readme evidence.
    Steps,
    Readme,
    /// User annotations: color label, categories, and a freeform note.
    Notes,
}

/// A per-mod detail view (MO2's Mod Info dialog): the file list and any readme
/// text are gathered once when the window opens; conflicts and install roots are
/// read live from the content index / config each frame.
/// Text buffers the owner edits in the Overview and Notes tabs, seeded from
/// the mod's metadata when the window opens.
pub(crate) struct ModDetailsEdits
{
    pub(crate) display_name: String,
    pub(crate) summary: String,
    pub(crate) description: String,
    pub(crate) note: String,
}

pub(crate) struct ModDetailsView
{
    pub(crate) id: String,
    pub(crate) tab: ModDetailsTab,
    pub(crate) edits: ModDetailsEdits,
    /// Relative file paths under the mod's library source root.
    pub(crate) files: Vec<String>,
    /// `(relative path, contents)` for readme-like files found in the mod.
    pub(crate) readmes: Vec<(String, String)>,
    pub(crate) source_root: Option<PathBuf>,
    pub(crate) new_category: String,
    pub(crate) file_search: String,
    /// External-tool step paths this mod shares with another enabled mod, keyed
    /// by lowercase package path (computed when the window opens).
    pub(crate) manual_step_peers: BTreeMap<String, Vec<String>>,
    /// Content targets this mod provides in the selected profile, for copying
    /// an asset-picking command (computed when the window opens).
    pub(crate) compose_targets: Vec<String>,
    /// The lines this mod loses in one conflicted file, loaded on request from
    /// the Conflicts tab (never recomputed per frame).
    pub(crate) conflict_preview: Option<(String, Vec<ProviderDifference>)>,
    /// Game file targets this mod's external steps declare they write (with
    /// any other mods writing the same), loaded on request from the Steps tab.
    pub(crate) step_targets: Option<Vec<ManualStepTarget>>,
    /// Captured rollback versions, loaded when the Versions tab is first shown.
    pub(crate) versions: Option<Vec<ModVersionEntry>>,
}
