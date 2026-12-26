//! The one folder a launch mounts over the mods' own: the plan's single files and its edited archives, each at its path in the game.

use super::edited_archives::{EditedCopy, prepare_edited_copies};
use super::{AppError, Path, PathBuf, copy_file_atomic, fs, log_warn, state_directory, unix_now};
use super::super::vfs_plan::VfsMountPlan;
use crate::prelude::ErrorContext;
use crate::reporting::containing_directory;

/// The staged folder, removed when the launch is over, whichever way it ends.
#[derive(Debug)]
pub(super) struct StagedOverlay
{
    folder: PathBuf,
    /// The edited archives in it.
    pub(super) archives: Vec<EditedCopy>,
}

impl StagedOverlay
{
    /// Stage what the plan lays over its mounts, making the edited archives
    /// that are not up to date. Nothing outside the state folder is written.
    pub(super) fn build(game_root: &Path, plan: &VfsMountPlan) -> Result<Self, AppError>
    {
        let unique = format!("vfs-launch-{}-{}", std::process::id(), unix_now());
        let mut staged = Self {
            folder: state_directory(game_root).join("tmp").join(unique),
            archives: Vec::new(),
        };
        fs::create_dir_all(&staged.folder)
            .with_context(|| return format!("create {}", staged.folder.display()))?;
        for file in &plan.files
        {
            copy_file_atomic(Path::new(&file.source), &staged.place_for(&file.target)?)?;
        }
        // Held until each edited archive has its second name in the staged
        // folder: from then on no other launch can take it away.
        let _run_lock = crate::planning::acquire_run_lock(game_root)?;
        staged.archives = prepare_edited_copies(game_root, plan)?;
        for archive in &staged.archives
        {
            let place = staged.place_for(&archive.target)?;
            // A link, because an archive can be many gigabytes and a launch
            // needs no copy of its own: one the game wrote into is made again.
            if fs::hard_link(&archive.path, &place).is_err()
            {
                copy_file_atomic(&archive.path, &place)?;
            }
        }
        return Ok(staged);
    }

    pub(super) fn folder(&self) -> &Path
    {
        return &self.folder;
    }

    /// Where a target goes in the staged folder, with its own folder made.
    fn place_for(&self, target: &str) -> Result<PathBuf, AppError>
    {
        if !crate::reporting::is_contained_relative_path(target)
        {
            return Err(AppError::Usage(format!("unsafe VFS file target: {target}")));
        }
        let place = self.folder.join(target);
        fs::create_dir_all(containing_directory(&place))
            .with_context(|| return format!("create the folder of {}", place.display()))?;
        return Ok(place);
    }
}

impl Drop for StagedOverlay
{
    fn drop(&mut self)
    {
        if self.folder.exists()
            && let Err(err) = fs::remove_dir_all(&self.folder)
        {
            log_warn!("could not remove the staged overlay {}: {err}", self.folder.display());
        }
    }
}

#[cfg(test)]
mod tests;
