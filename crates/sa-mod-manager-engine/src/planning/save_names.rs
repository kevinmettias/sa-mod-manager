//! Which file names are saves of the game, settled once for each operation.
//!
//! A deployment judges the same file in several steps: the winner scan, the
//! preview, the merge and the copy. The game's save strategy may be a package
//! plugin that runs for every question, so the answers are kept while an
//! operation holds its packages, and every step reads the same one. A strategy
//! that cannot say is an error for whoever asks: a file that may be a save is
//! never deployed on a guess.

#[cfg(test)]
mod tests;

use super::copy_journal::is_runtime_layer_file;
use crate::capabilities::SaveMatcher;
use crate::game::GameContext;
use crate::prelude::*;
use std::cell::RefCell;
use std::sync::{Arc, Mutex, PoisonError};

thread_local! {
    /// The answers the operation on this thread keeps.
    static HELD: RefCell<Option<SaveNameAnswers>> = const { RefCell::new(None) };
}

/// The answers of one operation. A clone shares them, so the threads an
/// operation starts read and add to the same ones.
#[derive(Clone, Default)]
pub(super) struct SaveNameAnswers
{
    by_name: Arc<Mutex<BTreeMap<(PathBuf, String), bool>>>,
}

/// Keeps the answers for this thread until it drops.
pub(super) struct HeldSaveNames
{
    before: Option<SaveNameAnswers>,
}

impl SaveNameAnswers
{
    /// The answers the calling thread keeps, or an empty set.
    pub(super) fn of_this_thread() -> Self
    {
        return HELD.with_borrow(Option::clone).unwrap_or_default();
    }

    pub(super) fn hold(&self) -> HeldSaveNames
    {
        return HeldSaveNames { before: HELD.replace(Some(self.clone())) };
    }

    fn get(&self, key: &(PathBuf, String)) -> Option<bool>
    {
        return self.by_name.lock().unwrap_or_else(PoisonError::into_inner).get(key).copied();
    }

    fn keep(&self, key: (PathBuf, String), is_save: bool)
    {
        self.by_name.lock().unwrap_or_else(PoisonError::into_inner).insert(key, is_save);
    }
}

impl Drop for HeldSaveNames
{
    fn drop(&mut self)
    {
        HELD.set(self.before.take());
    }
}

/// Whether the game at `game_root` calls `name` a save file. Outside an
/// operation nothing is kept and the strategy is asked each time.
pub(super) fn is_save_name(game_root: &Path, name: &str) -> Result<bool, AppError>
{
    let key = (game_root.to_path_buf(), name.to_string());
    let answers = SaveNameAnswers::of_this_thread();
    if let Some(is_save) = answers.get(&key)
    {
        return Ok(is_save);
    }
    let is_save = GameContext::resolve(game_root)
        .is_save_file_name(name)
        .with_context(|| format!("`{name}` is not deployed, because it may be a save file"))?;
    answers.keep(key, is_save);
    return Ok(is_save);
}

/// Refuse an operation before it copies anything when the game's save strategy
/// cannot say which of its files are saves. Declared name rules always answer,
/// so only a plugin is asked here, and the copy reuses what it said.
/// `sources` lists the files and folders the operation deploys, and is only
/// called when there is a plugin to ask.
pub(super) fn settle_save_names(
    game_root: &Path,
    sources: impl FnOnce() -> Result<Vec<PathBuf>, AppError>,
) -> Result<(), AppError>
{
    let context = GameContext::resolve(game_root);
    let Some(SaveMatcher::Plugin(_)) = context.save_matcher()? else
    {
        return Ok(());
    };
    for source in sources()?
    {
        if !source.exists()
        {
            continue;
        }
        for file in collect_files_recursive(&source)?
        {
            let Some(name) = file.file_name().and_then(OsStr::to_str) else
            {
                continue;
            };
            if !is_runtime_layer_file(&file)
            {
                is_save_name(game_root, name)?;
            }
        }
    }
    return Ok(());
}
