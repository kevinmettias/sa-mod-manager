//! Maps the game folder a journal's records name onto where that folder is now, after a move or a copy.

use super::super::copy_journal::GAME_ROOT_RECORD;
use super::{PathBuf, Path, is_same_game_path, unescape_value, split_escaped_fields};

/// A journal's game folder as its records name it and as it is now, once the
/// folder has moved or been copied since the journal was written. Every record
/// names its file by absolute path, so after Steam's "Move install folder", a
/// renamed folder or a copy they name the old place; the same place in the
/// current folder is the one meant. A relocated record passes every check any
/// record does: it must lie in the game folder and hold what the transaction
/// left there.
pub(super) struct JournalRelocation
{
    pub(super) recorded: PathBuf,
    pub(super) current: PathBuf,
}

impl JournalRelocation
{
    /// The relocation for a journal rolled back in `game_root`: `None` while
    /// the game is where the journal says, or when the journal cannot say.
    pub(super) fn for_journal(records: &str, game_root: &Path) -> Option<Self>
    {
        let recorded = recorded_game_root(records)?;
        if is_same_game_path(&recorded.to_string_lossy(), &game_root.to_string_lossy())
        {
            return None;
        }
        return Some(Self {
            recorded,
            current: game_root.to_path_buf(),
        });
    }

    pub(super) fn relocate(&self, path: PathBuf) -> PathBuf
    {
        return match path.strip_prefix(&self.recorded)
        {
            Ok(inside) => self.current.join(inside),
            Err(_) => path,
        };
    }
}

/// The game folder a journal's records name: its `game_root=` header, or, in a
/// journal written before the header, the folder holding the state folder its
/// first backup went to.
pub(super) fn recorded_game_root(records: &str) -> Option<PathBuf>
{
    if let Some(value) = records.lines().find_map(|line| line.strip_prefix(GAME_ROOT_RECORD))
    {
        let value = unescape_value(value);
        return (!value.is_empty()).then(|| PathBuf::from(value));
    }
    let backup = records.lines().find_map(|line| line.strip_prefix("backup="))?;
    let fields = split_escaped_fields(backup);
    let backup_path = PathBuf::from(unescape_value(fields.get(1)?));
    return crate::reporting::game_root_of_state_path(&backup_path);
}
