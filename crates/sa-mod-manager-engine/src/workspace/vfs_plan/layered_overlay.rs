//! The mounts, file overlays and edited archives of a plan, kept so that the later mod wins across the three kinds.

use super::{AppError, Path, PathBuf, VfsArchiveEdit, VfsEditedArchive, VfsFile, VfsMount};
use crate::planning::{ArchiveEdits, ArchiveReplacement, OwedArchiveEdit, OwedArchiveEdits};
use crate::prelude::{BTreeMap, BTreeSet};

/// A plan being built in deployment order.
///
/// A provider mounts folders in order, then lays every file overlay over all
/// of them. Within one kind the later entry wins on its own; an earlier mod's
/// file overlay would beat a later mod's whole folder, so it is dropped when
/// the folder brings the same file.
///
/// An edited archive is one more file overlay. As in a run, archives are
/// filled last, and a mod that brings an archive whole replaces it with
/// everything earlier mods put into it.
#[derive(Debug, Default)]
pub(super) struct LayeredOverlay
{
    mounts: Vec<VfsMount>,
    files: Vec<VfsFile>,
    owed: OwedArchiveEdits,
    /// The file last laid at each path, alone or in a folder, by [`target_key`].
    placed: BTreeMap<String, PathBuf>,
}

/// What a finished overlay holds.
#[derive(Debug)]
pub(super) struct OverlayLayers
{
    pub(super) mounts: Vec<VfsMount>,
    pub(super) files: Vec<VfsFile>,
    pub(super) archives: Vec<VfsEditedArchive>,
}

impl LayeredOverlay
{
    /// Lay one mod file over everything added so far.
    pub(super) fn push_file(&mut self, file: VfsFile)
    {
        self.owed.forget_archive(Path::new(&file.target));
        self.placed.insert(target_key(&file.target), PathBuf::from(&file.source));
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
            self.owed.forget_archive(Path::new(&target));
            self.placed.insert(target_key(&target), source);
        }
        self.mounts.push(mount);
    }

    /// Put a mod file, which would lie at `target`, into an archive instead.
    pub(super) fn push_archive_edit(&mut self, mod_id: &str, target: &str, edit: ArchiveReplacement)
    {
        self.owed.owe(OwedArchiveEdit { mod_id: mod_id.to_string(), target: PathBuf::from(target), edit });
    }

    /// The file whose bytes the game reads for `target`: the one that goes into
    /// an archive for it, or else the one at the path.
    pub(super) fn deciding_file(&self, target: &Path) -> Option<&Path>
    {
        if let Some(owed) = self.owed.deciding(target)
        {
            return Some(&owed.edit.payload);
        }
        return self.placed.get(&target_key(&target.to_string_lossy())).map(PathBuf::as_path);
    }

    /// Lay a file the manager made where the mod file it was made from goes:
    /// into the same archive, or over it. It brings no archive of a mod's, so
    /// nothing that goes into one is forgotten.
    pub(super) fn push_generated(&mut self, target: &Path, file: VfsFile)
    {
        let source = PathBuf::from(&file.source);
        if let Some(decided) = self.owed.deciding(target).cloned()
        {
            let edit = ArchiveReplacement { payload: source, ..decided.edit };
            self.owed.owe(OwedArchiveEdit { edit, ..decided });
            return;
        }
        self.placed.insert(target_key(&file.target), source);
        self.files.push(file);
    }

    /// The finished layers. An archive is edited as the last mod to bring it
    /// left it, or else as the game has it.
    pub(super) fn into_layers(mut self, game_root: &Path) -> Result<OverlayLayers, AppError>
    {
        let mut archives = Vec::new();
        for wanted in self.owed.by_archive()
        {
            let target = wanted.archive.to_string_lossy().replace('\\', "/");
            let key = target_key(&target);
            let archive = self
                .placed
                .get(&key)
                .cloned()
                .unwrap_or_else(|| return game_root.join(&wanted.archive));
            if !archive.is_file()
            {
                return Err(missing_archive(&wanted, &target));
            }
            // The edited copy covers the loose one it is made from.
            self.files.retain(|file| return target_key(&file.target) != key);
            archives.push(VfsEditedArchive {
                target,
                archive: archive.display().to_string(),
                edits: wanted.edits.into_iter().map(planned_edit).collect(),
            });
        }
        return Ok(OverlayLayers { mounts: self.mounts, files: self.files, archives });
    }
}

fn planned_edit(owed: OwedArchiveEdit) -> VfsArchiveEdit
{
    return VfsArchiveEdit {
        mod_id: owed.mod_id,
        entry: owed.edit.entry,
        payload: owed.edit.payload.display().to_string(),
    };
}

fn missing_archive(wanted: &ArchiveEdits, target: &str) -> AppError
{
    let (mod_id, file) = wanted
        .edits
        .last()
        .map_or_else(Default::default, |owed| return (owed.mod_id.clone(), owed.target.display().to_string()));
    return AppError::Usage(format!(
        "`{mod_id}` cannot put {file} into {target}: neither the game nor a mod has that archive"
    ));
}

/// One path under any spelling, folded as a run folds its destinations.
fn target_key(target: &str) -> String
{
    return target.replace('\\', "/").to_lowercase();
}
