//! Case-folded destination identities and the destinations a rollback leaves as they are.

use super::{BTreeSet, Path};

/// Destinations a rollback leaves as they are. A journal names a file by the
/// spelling its writer used (a mod's own `ModLoader/` folder, the game root as
/// the run was given it), so a kept file is matched by its identity, not by
/// one exact path.
#[derive(Default)]
pub(super) struct KeptDestinations
{
    pub(super) identities: BTreeSet<String>,
}

impl KeptDestinations
{
    pub(super) fn keep(&mut self, dest: &Path)
    {
        self.identities.insert(kept_identity(dest));
    }

    pub(super) fn has_identity(&self, dest: &Path) -> bool
    {
        return self.identities.contains(&kept_identity(dest));
    }
}

pub(super) fn kept_identity(dest: &Path) -> String
{
    let absolute = std::path::absolute(dest).unwrap_or_else(|_| dest.to_path_buf());
    return destination_identity(&absolute);
}

/// The identity rollback uses for a destination path: forward slashes and
/// lowercase, matching the case-insensitive file systems the supported games
/// run on. NTFS folds case beyond ASCII (`Ä`/`ä`, Cyrillic), so the fold is
/// Unicode: two spellings of one file must be one identity, or the first
/// spelling's stale hash reads as a conflict.
pub(super) fn destination_identity(path: &Path) -> String
{
    return path
        .to_string_lossy()
        .replace('\\', "/")
        .to_lowercase();
}
