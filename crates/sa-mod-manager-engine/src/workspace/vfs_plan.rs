use crate::prelude::*;

mod layered_overlay;
mod overlay_targets;
mod profile_mounts;
mod semantic_merges;
mod strategy_answers;
mod unapplied_settings;

pub use self::profile_mounts::collect_vfs_mount_plan;

/// One directory a VFS provider would overlay: an absolute source directory and
/// the game-relative directory it must appear at.
#[derive(Clone, Debug, Serialize)]
pub struct VfsMount
{
    pub mod_id: String,
    pub load_order: i32,
    pub source: String,
    pub target: String,
    pub kind: String,
}

/// A single-file overlay. Directory-only providers (USVFS) need the manager to
/// stage these, so they are listed separately from directory mounts.
#[derive(Clone, Debug, Serialize)]
pub struct VfsFile
{
    pub mod_id: String,
    pub load_order: i32,
    pub source: String,
    pub target: String,
    pub kind: String,
}

/// An archive the game must see with mod files inside it, because the game's
/// deployment strategy puts them there. A launch mounts an edited copy over it;
/// a plan only says what the copy is made from.
#[derive(Clone, Debug, Serialize)]
pub struct VfsEditedArchive
{
    /// The archive's path in the game, where the edited copy appears.
    pub target: String,
    /// The archive the copy is made from: the game's own, or the one a mod
    /// placed at that path.
    pub archive: String,
    /// In the order they are applied: of two edits of one entry, the later wins.
    pub edits: Vec<VfsArchiveEdit>,
}

/// One mod file that becomes an entry of an archive.
#[derive(Clone, Debug, Serialize)]
pub struct VfsArchiveEdit
{
    pub mod_id: String,
    pub entry: String,
    pub payload: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct VfsMountPlan
{
    pub profile: String,
    pub game_root: String,
    /// Directory mounts in application order: later mounts win.
    pub mounts: Vec<VfsMount>,
    /// File-level overlays (for example a single `.asi` at the root).
    pub files: Vec<VfsFile>,
    /// Archives with mod files put into them, laid over the mounts like files.
    pub archives: Vec<VfsEditedArchive>,
    pub notes: Vec<String>,
}

#[cfg(test)]
mod tests;
