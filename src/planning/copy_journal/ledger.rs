//! What one deployment has put in place so far, and the archive edits it still owes.

// these locks guard leaf state and are never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
use std::sync::{Mutex, MutexGuard};
use super::deployment::ArchiveReplacement;
use super::{destination_key, state_directory, temporary_sibling, winner_destination_key};
use crate::prelude::*;

/// One mod file waiting to become an archive entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OwedArchiveEdit
{
    pub(crate) mod_id: String,
    /// Where the file would lie loose, relative to the game folder. Merges and
    /// patches name a file by this path.
    pub(crate) target: PathBuf,
    pub(crate) edit: ArchiveReplacement,
}

/// One archive and everything that goes into it, in deployment order.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ArchiveEdits
{
    /// Relative to the game folder.
    pub(crate) archive: PathBuf,
    pub(crate) edits: Vec<OwedArchiveEdit>,
}

/// The archive edits a deployment asked for, held back until every mod file is
/// in place. An edit rewrites the whole archive, so each archive is rewritten
/// once, with all of its edits.
#[derive(Debug, Default)]
pub(crate) struct OwedArchiveEdits
{
    edits: Vec<OwedArchiveEdit>,
    /// The archives the edits go into, by destination key.
    archives: BTreeSet<String>,
    generated: GeneratedPayloads,
}

impl OwedArchiveEdits
{
    pub(crate) fn owe(&mut self, edit: OwedArchiveEdit)
    {
        self.archives.insert(path_key(&edit.edit.archive));
        self.edits.push(edit);
    }

    /// A mod file has taken the place of the whole archive at `placed`, so what
    /// was to go into the archive before it no longer matters.
    pub(crate) fn forget_archive(&mut self, placed: &Path)
    {
        if self.edits.is_empty()
        {
            return;
        }
        let key = path_key(placed);
        if self.archives.remove(&key)
        {
            self.edits.retain(|owed| return path_key(&owed.edit.archive) != key);
        }
    }

    /// The edit whose bytes the game would read for `target`: the last one.
    pub(crate) fn deciding(&self, target: &Path) -> Option<&OwedArchiveEdit>
    {
        let key = path_key(target);
        return self.edits.iter().rev().find(|owed| return path_key(&owed.target) == key);
    }

    /// Put bytes the manager made (a merge, a patched config) where the mod
    /// file they were made from goes. Answers whether that is in an archive.
    pub(crate) fn owe_generated(
        &mut self,
        game_root: &Path,
        target: &Path,
        content: &[u8],
    ) -> Result<bool, AppError>
    {
        let Some(decided) = self.deciding(target).cloned() else
        {
            return Ok(false);
        };
        let payload = self.generated.store(game_root, content)?;
        self.edits.push(OwedArchiveEdit { edit: ArchiveReplacement { payload, ..decided.edit }, ..decided });
        return Ok(true);
    }

    /// The edits grouped by archive, archives in the order they were first asked for.
    pub(crate) fn by_archive(&self) -> Vec<ArchiveEdits>
    {
        let mut archives: Vec<ArchiveEdits> = Vec::new();
        let mut places: BTreeMap<String, usize> = BTreeMap::new();
        for owed in &self.edits
        {
            let place = *places.entry(path_key(&owed.edit.archive)).or_insert(archives.len());
            match archives.get_mut(place)
            {
                Some(known) => known.edits.push(owed.clone()),
                None => archives.push(ArchiveEdits {
                    archive: owed.edit.archive.clone(),
                    edits: vec![owed.clone()],
                }),
            }
        }
        return archives;
    }
}

/// Bytes the manager made for archive entries, on disk until the archives are
/// written. The files go when this does.
#[derive(Debug, Default)]
struct GeneratedPayloads
{
    files: Vec<PathBuf>,
}

impl GeneratedPayloads
{
    fn store(&mut self, game_root: &Path, content: &[u8]) -> Result<PathBuf, AppError>
    {
        let folder = state_directory(game_root).join("staging");
        fs::create_dir_all(&folder).with_context(|| format!("create {}", folder.display()))?;
        let file = temporary_sibling(&folder.join(format!("archive-entry-{}", self.files.len())));
        fs::write(&file, content).with_context(|| format!("write {}", file.display()))?;
        self.files.push(file.clone());
        return Ok(file);
    }
}

impl Drop for GeneratedPayloads
{
    fn drop(&mut self)
    {
        for file in &self.files
        {
            if let Err(err) = fs::remove_file(file)
            {
                log_warn!("could not remove {}: {err}", file.display());
            }
        }
    }
}

fn path_key(relative: &Path) -> String
{
    return destination_key(&relative.to_string_lossy());
}

/// The state of one journaled transaction that its journal alone cannot answer
/// quickly. Every step of the transaction shares it, copy workers included.
#[derive(Debug, Default)]
pub(crate) struct DeploymentLedger
{
    /// Files the transaction created, by destination key. Rollback deletes
    /// them, so a later step that changes one has no original to back up.
    created: Mutex<BTreeSet<String>>,
    owed: Mutex<OwedArchiveEdits>,
}

impl DeploymentLedger
{
    pub(super) fn note_created(&self, dest: &Path, game_root: &Path)
    {
        locked(&self.created).insert(winner_destination_key(dest, game_root));
    }

    pub(super) fn has_created(&self, dest: &Path, game_root: &Path) -> bool
    {
        return locked(&self.created).contains(&winner_destination_key(dest, game_root));
    }

    pub(in crate::planning) fn owe(&self, edit: OwedArchiveEdit)
    {
        locked(&self.owed).owe(edit);
    }

    pub(super) fn forget_archive(&self, placed: &Path)
    {
        locked(&self.owed).forget_archive(placed);
    }

    pub(in crate::planning) fn deciding(&self, target: &Path) -> Option<OwedArchiveEdit>
    {
        return locked(&self.owed).deciding(target).cloned();
    }

    /// As [`OwedArchiveEdits::owe_generated`].
    pub(in crate::planning) fn owe_generated(
        &self,
        game_root: &Path,
        target: &Path,
        content: &[u8],
    ) -> Result<bool, AppError>
    {
        return locked(&self.owed).owe_generated(game_root, target, content);
    }

    /// Hand over what is owed; nothing is owed afterwards.
    pub(super) fn take_owed(&self) -> OwedArchiveEdits
    {
        return std::mem::take(&mut *locked(&self.owed));
    }
}

fn locked<T>(state: &Mutex<T>) -> MutexGuard<'_, T>
{
    return state.lock().unwrap_or_else(|poisoned| return poisoned.into_inner());
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn owed(target: &str, archive: &str, entry: &str, payload: &str) -> OwedArchiveEdit
    {
        return OwedArchiveEdit {
            mod_id: "cars".to_string(),
            target: PathBuf::from(target),
            edit: ArchiveReplacement {
                archive: PathBuf::from(archive),
                entry: entry.to_string(),
                payload: PathBuf::from(payload),
            },
        };
    }

    #[test]
    fn edits_of_one_archive_form_one_group_whatever_its_spelling()
    {
        let mut edits = OwedArchiveEdits::default();
        let first = owed("a.dff", "models/gta3.img", "a.dff", "one/a.dff");
        let other = owed("b.dff", "models/player.img", "b.dff", "one/b.dff");
        let second = owed("a.dff", "Models\\GTA3.img", "a.dff", "two/a.dff");
        for edit in [&first, &other, &second]
        {
            edits.owe(edit.clone());
        }

        assert_eq!(edits.deciding(Path::new("A.dff")), Some(&second), "the last mod decides");
        assert_eq!(
            edits.by_archive(),
            vec![
                ArchiveEdits { archive: PathBuf::from("models/gta3.img"), edits: vec![first, second] },
                ArchiveEdits { archive: PathBuf::from("models/player.img"), edits: vec![other] },
            ]
        );
    }

    #[test]
    fn generated_bytes_follow_the_file_they_were_made_from()
    {
        let root = crate::test_support::test_fixture_root("owed-archive-edits");
        let mut edits = OwedArchiveEdits::default();
        edits.owe(owed("data/a.dat", "models/gta3.img", "a.dat", "one/a.dat"));

        assert!(!edits.owe_generated(&root, Path::new("data/b.dat"), b"loose").fixture("a loose file"));
        assert!(edits.owe_generated(&root, Path::new("DATA/a.dat"), b"merged").fixture("an archived file"));

        let decided = edits.deciding(Path::new("data/a.dat")).cloned().fixture("the merged edit");
        assert_eq!((decided.mod_id.as_str(), decided.edit.entry.as_str()), ("cars", "a.dat"));
        assert_eq!(fs::read(&decided.edit.payload).fixture("read the payload"), b"merged");
        drop(edits);
        assert!(!decided.edit.payload.exists(), "nothing is left behind");
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_mod_that_replaces_the_archive_drops_only_the_edits_before_it()
    {
        let mut edits = OwedArchiveEdits::default();
        edits.owe(owed("a.dff", "models/gta3.img", "a.dff", "one/a.dff"));
        let kept = owed("b.dff", "models/player.img", "b.dff", "one/b.dff");
        edits.owe(kept.clone());

        edits.forget_archive(Path::new("models/GTA3.img"));
        let after = owed("c.dff", "models/gta3.img", "c.dff", "two/c.dff");
        edits.owe(after.clone());

        let groups: Vec<Vec<OwedArchiveEdit>> = edits.by_archive().into_iter().map(|archive| return archive.edits).collect();
        assert_eq!(groups, vec![vec![kept], vec![after]]);
    }
}
