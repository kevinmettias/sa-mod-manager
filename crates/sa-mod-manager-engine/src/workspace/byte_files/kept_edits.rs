//! Keeping the edits of a game's file in a profile. The file stays as it is: a run puts the bytes in, as it
//! does with the other patches of the profile, and takes them out again afterwards.

use crate::planning::byte_patches_between;
use crate::prelude::{AppError, Path, PathBuf, read_active_profile};
use crate::workspace::profile_patch::{add_profile_patch_operations, list_profile_patches};
use sa_mod_manager_byte_editing::source::ByteSource;
use super::{ByteFile, cannot};

/// What was kept.
#[derive(Clone, Debug)]
pub struct KeptEdits
{
    pub profile: String,
    /// The file, as the profile names it.
    pub target: String,
    pub count: usize,
}

/// Where a file is in the folder of the game.
fn place_in_game(game_root: &Path, path: &Path) -> Result<PathBuf, AppError>
{
    let whole = |path: &Path| return path.canonicalize().map_err(|err| return cannot("find", path, &err));
    let (root, file) = (whole(game_root)?, whole(path)?);
    return file.strip_prefix(&root).map(Path::to_path_buf).map_err(|_| {
        return AppError::Usage(format!("{} is not in the folder of the game, {}", path.display(), game_root.display()));
    });
}

/// Keep what makes `after` out of the file in `path`, without changing that. Without a name it is the
/// profile that is active.
pub fn keep_edits_in_profile(game_root: &Path, profile: Option<&str>, path: &Path, before: &[u8], after: &[u8]) -> Result<KeptEdits, AppError>
{
    let target = place_in_game(game_root, path)?.to_string_lossy().replace('\\', "/");
    let mut operations = byte_patches_between(before, after).map_err(|why| return AppError::Usage(format!("{target}: {why}")))?;
    let profile = profile.map_or_else(|| return read_active_profile(game_root), str::to_string);
    let kept: Vec<serde_json::Value> = list_profile_patches(game_root, &profile)?.into_values().filter_map(|kept| return kept.as_array().cloned()).flatten().collect();
    operations.retain(|operation| return !kept.contains(operation));
    if operations.is_empty()
    {
        return Err(AppError::Usage(format!("{target} has no change that `{profile}` does not keep already")));
    }
    let count = operations.len();
    let target = add_profile_patch_operations(game_root, &profile, &target, operations)?;
    return Ok(KeptEdits { profile, target, count });
}

impl ByteFile
{
    /// Keep the changes that are not written yet in a profile, and go back to the file as it is.
    pub fn keep_in_profile(&mut self, game_root: &Path, profile: Option<&str>) -> Result<KeptEdits, AppError>
    {
        let whole = |source: &dyn ByteSource| {
            let length = usize::try_from(source.end()).unwrap_or(usize::MAX);
            return source.bytes(0, length).ok_or_else(|| return AppError::Usage(format!("{} cannot be read as a whole", self.path.display())));
        };
        let (before, after) = (whole(self.document.original())?, whole(&self.document)?);
        let kept = keep_edits_in_profile(game_root, profile, &self.path, &before, &after)?;
        *self = Self::open(&self.path)?;
        return Ok(kept);
    }
}
