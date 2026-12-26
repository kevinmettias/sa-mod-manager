//! Reading the files a game keeps beside a save from the place the save itself
//! was read from: its folder, or the save set revision that holds it.

use crate::prelude::{AppError, Path, fs};
use crate::workspace::{
    ContentStore, DefaultSave, DefaultSaveOrigin, SaveSetRevision, read_save_set_index,
    save_objects_root,
};
use std::io::Read;

/// The largest companion file read. The files games keep beside their saves
/// are small, and the name comes from package data.
const MAX_COMPANION_BYTES: u64 = 64 * 1024 * 1024;

/// The file `name` in the folder of a save on disk.
pub(crate) fn read_beside_file(save: &Path, name: &str) -> Result<Option<Vec<u8>>, AppError>
{
    return read_if_present(&save.with_file_name(name));
}

/// The file `name` beside the default save. A save that came from a save set
/// takes the file captured in the same revision: the one in the live folder
/// belongs to whatever was played last.
pub(crate) fn read_beside_default_save(
    game_root: &Path,
    save: &DefaultSave,
    name: &str,
) -> Result<Option<Vec<u8>>, AppError>
{
    let DefaultSaveOrigin::Vault { set, revision } = &save.origin else
    {
        return read_beside_file(&save.path, name);
    };
    let index = read_save_set_index(game_root, set)?;
    let Some(revision) = index.revisions.iter().find(|entry| return entry.id == *revision) else
    {
        return Ok(None);
    };
    let Some(sha256) = captured_beside(revision, &save.path, name) else
    {
        return Ok(None);
    };
    let store = ContentStore::new(save_objects_root(game_root));
    return read_if_present(&store.object_path(sha256));
}

/// The content hash of the file `name` captured in the folder of `save`.
/// `save` ends with the captured path, or is only the file name when the live
/// save folder is unknown.
fn captured_beside<'a>(revision: &'a SaveSetRevision, save: &Path, name: &str) -> Option<&'a str>
{
    let has_folder = save.parent().is_some_and(|folder| return !folder.as_os_str().is_empty());
    for root in &revision.roots
    {
        let captured = root.files.iter().find(|file| {
            let path = Path::new(&file.path);
            return if has_folder
            {
                save.ends_with(path)
            }
            else
            {
                path.file_name() == save.file_name()
            };
        });
        let Some(captured) = captured else
        {
            continue;
        };
        let folder = folder_of(&captured.path);
        let beside = root.files.iter().find(|file| {
            return folder_of(&file.path) == folder
                && file
                    .path
                    .get(folder.len()..)
                    .is_some_and(|rest| return rest.trim_start_matches('/').eq_ignore_ascii_case(name));
        });
        if let Some(beside) = beside
        {
            return Some(&beside.sha256);
        }
    }
    return None;
}

/// The folder part of a forward-slash relative path, empty at the root.
fn folder_of(path: &str) -> &str
{
    return path.rsplit_once('/').map_or("", |(folder, _)| return folder);
}

fn read_if_present(path: &Path) -> Result<Option<Vec<u8>>, AppError>
{
    let file = match fs::File::open(path)
    {
        Ok(file) => file,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(AppError::Usage(format!("read {}: {err}", path.display()))),
    };
    let mut bytes = Vec::new();
    file.take(MAX_COMPANION_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|err| return AppError::Usage(format!("read {}: {err}", path.display())))?;
    if u64::try_from(bytes.len()).is_ok_and(|size| return size > MAX_COMPANION_BYTES)
    {
        return Err(AppError::Usage(format!("{} is too large to read", path.display())));
    }
    return Ok(Some(bytes));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::{FixtureValue, PathBuf};
    use crate::workspace::{NewSaveSetSource, SaveRootSource, create_save_set};

    fn beside(root: &Path, save: &DefaultSave, name: &str) -> Option<String>
    {
        return read_beside_default_save(root, save, name)
            .fixture("read the file beside the save")
            .map(|bytes| return String::from_utf8_lossy(&bytes).into_owned());
    }

    #[test]
    fn a_save_from_a_save_set_takes_the_file_captured_with_it()
    {
        let root = std::env::temp_dir()
            .join(format!("sa-mod-manager-beside-save-{}", std::process::id()));
        let live = root.join("live");
        let slot = live.join("slot");
        fs::create_dir_all(&slot).fixture("create the live saves");
        for (path, text) in [
            (live.join("one.save"), "one"),
            (live.join("Profile.dat"), "captured"),
            (slot.join("two.save"), "two"),
            (slot.join("profile.dat"), "captured in the slot"),
        ]
        {
            fs::write(path, text).fixture("write a live file");
        }
        let roots = [SaveRootSource {
            label: "saves",
            path: live.as_path(),
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots))
            .fixture("create the save set");
        let index = read_save_set_index(&root, "main").fixture("read the save set");
        fs::write(live.join("Profile.dat"), "played since").fixture("change the live file");

        let save = |path: PathBuf, origin: DefaultSaveOrigin| {
            return DefaultSave {
                path,
                bytes: Vec::new(),
                origin,
            };
        };
        let vault = || {
            return DefaultSaveOrigin::Vault {
                set: "main".to_string(),
                revision: index.active.clone().fixture("active revision"),
            };
        };
        let captured = save(live.join("one.save"), vault());
        assert_eq!(beside(&root, &captured, "profile.dat").as_deref(), Some("captured"));
        assert_eq!(beside(&root, &captured, "other.dat"), None);
        let in_slot = save(slot.join("two.save"), vault());
        assert_eq!(beside(&root, &in_slot, "profile.dat").as_deref(), Some("captured in the slot"));
        let without_live_folder = save(PathBuf::from("two.save"), vault());
        assert_eq!(
            beside(&root, &without_live_folder, "profile.dat").as_deref(),
            Some("captured in the slot")
        );
        let live_save = save(live.join("one.save"), DefaultSaveOrigin::LiveRoot);
        assert_eq!(beside(&root, &live_save, "Profile.dat").as_deref(), Some("played since"));
        assert_eq!(beside(&root, &live_save, "other.dat"), None);
        crate::test_support::remove_fixture_tree(&root);
    }
}
