//! Where a payload folder the manager does not recognize is placed, per game.

#[cfg(test)]
use super::{GameAdapterId, Path, PathBuf, normalize_path};

/// Whether a payload source names one file or a folder.
#[derive(Clone, Copy)]
pub(crate) enum SourceShape
{
    File,
    Folder,
}

impl SourceShape
{
    pub(super) fn is_file(self) -> bool
    {
        return matches!(self, SourceShape::File);
    }
}

/// Unknown top-level payload folders: GTA IV and GTA V have no ModLoader, so a
/// folder the manager does not recognise keeps its own name under the game root
/// (`menyooStuff/` for Menyoo) instead of being flattened. SA and Saints Row
/// route their payloads, so an unknown folder has no automatic target.
#[cfg(test)]
impl GameAdapterId
{
    pub(crate) fn unknown_folder_target(
        self,
        game_root: &Path,
        source: &str,
        source_shape: SourceShape,
    ) -> Option<PathBuf>
    {
        let source_is_file = source_shape.is_file();
        let keeps_unknown_folders = self.placement_strategy().keeps_unknown_folders();
        if !keeps_unknown_folders
        {
            return None;
        }
        let source = normalize_path(source);
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if source_is_file || source.is_empty() || source == "."
        {
            return None;
        }
        return Some(game_root.join(&source));
    }
}
