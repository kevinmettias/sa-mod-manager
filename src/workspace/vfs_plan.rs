use crate::prelude::*;

mod layered_overlay;
mod overlay_targets;
mod profile_mounts;
mod semantic_merges;
mod strategy_answers;
mod unapplied_settings;

pub(crate) use self::profile_mounts::collect_vfs_mount_plan;

/// One directory a VFS provider would overlay: an absolute source directory and
/// the game-relative directory it must appear at.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct VfsMount
{
    pub(crate) mod_id: String,
    pub(crate) load_order: i32,
    pub(crate) source: String,
    pub(crate) target: String,
    pub(crate) kind: String,
}

/// A single-file overlay. Directory-only providers (USVFS) need the manager to
/// stage these, so they are listed separately from directory mounts.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct VfsFile
{
    pub(crate) mod_id: String,
    pub(crate) load_order: i32,
    pub(crate) source: String,
    pub(crate) target: String,
    pub(crate) kind: String,
}

/// An archive the game must see with mod files inside it, because the game's
/// deployment strategy puts them there. A launch mounts an edited copy over it;
/// a plan only says what the copy is made from.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct VfsEditedArchive
{
    /// The archive's path in the game, where the edited copy appears.
    pub(crate) target: String,
    /// The archive the copy is made from: the game's own, or the one a mod
    /// placed at that path.
    pub(crate) archive: String,
    /// In the order they are applied: of two edits of one entry, the later wins.
    pub(crate) edits: Vec<VfsArchiveEdit>,
}

/// One mod file that becomes an entry of an archive.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct VfsArchiveEdit
{
    pub(crate) mod_id: String,
    pub(crate) entry: String,
    pub(crate) payload: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct VfsMountPlan
{
    pub(crate) profile: String,
    pub(crate) game_root: String,
    /// Directory mounts in application order: later mounts win.
    pub(crate) mounts: Vec<VfsMount>,
    /// File-level overlays (for example a single `.asi` at the root).
    pub(crate) files: Vec<VfsFile>,
    /// Archives with mod files put into them, laid over the mounts like files.
    pub(crate) archives: Vec<VfsEditedArchive>,
    pub(crate) notes: Vec<String>,
}

#[cfg(test)]
mod tests;
