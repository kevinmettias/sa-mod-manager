//! The mounts, file overlays and edited archives of a plan, kept so that the later mod wins across the three kinds.

use super::{AppError, Path, PathBuf, VfsArchiveEdit, VfsEditedArchive, VfsFile, VfsMount};
use crate::planning::ArchiveReplacement;
use crate::prelude::{BTreeMap, BTreeSet};

/// A plan being built in deployment order.
///
/// A provider mounts folders in order, then lays every file overlay over all
/// of them. Within one kind the later entry wins on its own; an earlier mod's
/// file overlay would beat a later mod's whole folder, so it is dropped when
/// the folder brings the same file.
///
/// An edited archive is one more file overlay, made from whatever is at its
/// path when the first mod file goes into it. As in a run, a mod that later
/// brings the archive whole replaces it with everything put into it.
#[derive(Debug, Default)]
pub(super) struct LayeredOverlay
{
    mounts: Vec<VfsMount>,
    files: Vec<VfsFile>,
    /// By [`target_key`] of the archive's path.
    archives: BTreeMap<String, VfsEditedArchive>,
    /// The mod file last laid at each path, alone or in a folder, by
    /// [`target_key`].
    placed: BTreeMap<String, PathBuf>,
    /// Edits a later mod's whole archive replaced.
    notes: Vec<String>,
}

/// What a finished overlay holds.
pub(super) struct OverlayLayers
{
    pub(super) mounts: Vec<VfsMount>,
    pub(super) files: Vec<VfsFile>,
    pub(super) archives: Vec<VfsEditedArchive>,
    pub(super) notes: Vec<String>,
}

impl LayeredOverlay
{
    /// Lay one file over everything added so far.
    pub(super) fn push_file(&mut self, file: VfsFile)
    {
        self.place(&file.mod_id, PathBuf::from(&file.source), &file.target);
        self.files.push(file);
    }

    /// Mount one folder over everything added so far. `brought` are its files,
    /// each with its game-relative target.
    pub(super) fn push_mount(&mut self, mount: VfsMount, brought: Vec<(PathBuf, String)>)
    {
        let covered: BTreeSet<String> = brought.iter().map(|(_, target)| return target_key(target)).collect();
        self.files.retain(|file| return !covered.contains(&target_key(&file.target)));
        for (source, target) in brought
        {
            self.place(&mount.mod_id, source, &target);
        }
        self.mounts.push(mount);
    }

    /// Put a mod file into the archive at its path: the copy an earlier mod
    /// laid there, or else the game's own.
    pub(super) fn edit_archive(
        &mut self,
        game_root: &Path,
        mod_id: &str,
        edit: ArchiveReplacement,
    ) -> Result<(), AppError>
    {
        let target = edit.archive.to_string_lossy().replace('\\', "/");
        let key = target_key(&target);
        let planned = VfsArchiveEdit {
            mod_id: mod_id.to_string(),
            entry: edit.entry,
            payload: edit.payload.display().to_string(),
        };
        if let Some(known) = self.archives.get_mut(&key)
        {
            known.edits.push(planned);
            return Ok(());
        }
        let archive = self.placed.get(&key).cloned().unwrap_or_else(|| return game_root.join(&edit.archive));
        if !archive.is_file()
        {
            return Err(AppError::Usage(format!(
                "`{mod_id}` cannot put {} into {target}: neither the game nor a mod before it has that archive",
                edit.payload.display()
            )));
        }
        // The edited copy covers the loose one it is made from.
        self.files.retain(|file| return target_key(&file.target) != key);
        self.archives.insert(key, VfsEditedArchive {
            target,
            archive: archive.display().to_string(),
            edits: vec![planned],
        });
        return Ok(());
    }

    /// The mod file the game sees at `target`. An archive with mod files put
    /// into it is no mod's own any more.
    pub(super) fn mod_file_at(&self, target: &str) -> Option<&Path>
    {
        let key = target_key(target);
        if self.archives.contains_key(&key)
        {
            return None;
        }
        return self.placed.get(&key).map(PathBuf::as_path);
    }

    pub(super) fn into_layers(self) -> OverlayLayers
    {
        return OverlayLayers {
            mounts: self.mounts,
            files: self.files,
            archives: self.archives.into_values().collect(),
            notes: self.notes,
        };
    }

    fn place(&mut self, mod_id: &str, source: PathBuf, target: &str)
    {
        let key = target_key(target);
        if let Some(replaced) = self.archives.remove(&key)
        {
            let mut mods: Vec<&str> = replaced.edits.iter().map(|edit| return edit.mod_id.as_str()).collect();
            mods.dedup();
            self.notes.push(format!(
                "{mod_id}: its {target} replaces the archive whole, without the {} file(s) put into it before ({})",
                replaced.edits.len(),
                mods.join(", ")
            ));
        }
        self.placed.insert(key, source);
    }
}

/// One path under any spelling, folded as a run folds its destinations.
fn target_key(target: &str) -> String
{
    return target.to_lowercase();
}
