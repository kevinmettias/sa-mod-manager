//! Reading the files a game keeps beside a save from the place the save itself
//! was read from: its folder, or the save set revision that holds it.

use crate::prelude::{AppError, BTreeSet, Path, fs, log_warn, write_bytes_atomic};
use crate::workspace::{DefaultSave, DefaultSaveOrigin};
use std::io::Read;

/// The largest companion file read. The files games keep beside their saves
/// are small, and the name comes from package data.
const MAX_COMPANION_BYTES: u64 = 64 * 1024 * 1024;

/// The file `name` in the folder of a save on disk.
pub fn read_beside_file(save: &Path, name: &str) -> Result<Option<Vec<u8>>, AppError>
{
    return read_if_present(&save.with_file_name(name));
}

/// The file `name` beside the default save. A save that came from a save set
/// takes the file captured in the same revision: the one in the live folder
/// belongs to whatever was played last.
pub fn read_beside_default_save(save: &DefaultSave, name: &str) -> Result<Option<Vec<u8>>, AppError>
{
    return match &save.origin
    {
        DefaultSaveOrigin::Vault(stored) => stored.read_beside(name),
        DefaultSaveOrigin::LiveSession { .. } | DefaultSaveOrigin::LiveRoot => read_beside_file(&save.path, name),
    };
}

/// Keep the files of these names, as they are beside `save`, beside the copy of
/// it too, so that the copy says as much. The edit does not depend on it.
pub(super) fn keep_beside(save: &Path, copy: &Path, names: &BTreeSet<&str>)
{
    for name in names
    {
        let kept = read_beside_file(save, name).and_then(|bytes| {
            return bytes.map_or(Ok(()), |bytes| return write_bytes_atomic(&copy.with_file_name(name), &bytes));
        });
        if let Err(error) = kept
        {
            log_warn!("`{name}` is not kept with {}: {error}", copy.display());
        }
    }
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
    use crate::workspace::{NewSaveSetSource, SaveRootSource, SetSave, create_save_set, read_save_set_index};

    #[test]
    fn the_copy_of_a_save_has_the_files_beside_it_that_are_there()
    {
        let root = crate::test_support::test_fixture_root("keep-beside");
        let (save, copy) = (root.join("one.sav"), root.join("copies").join("one.sav"));
        fs::create_dir_all(root.join("copies")).fixture("create a folder");
        fs::write(root.join("profile.dat"), b"levels").fixture("write the companion");
        keep_beside(&save, &copy, &BTreeSet::from(["profile.dat", "missing.dat"]));
        assert_eq!(read_beside_file(&copy, "profile.dat").fixture("read"), Some(b"levels".to_vec()));
        assert_eq!(read_beside_file(&copy, "missing.dat").fixture("read"), None);
        fs::remove_dir_all(&root).fixture("remove the fixture");
    }

    fn beside(save: &DefaultSave, name: &str) -> Option<String>
    {
        return read_beside_default_save(save, name)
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
                written_unix: None,
                origin,
            };
        };
        let vault = |file: &str| {
            return DefaultSaveOrigin::Vault(SetSave {
                game_root: root.clone(),
                set: "main".to_string(),
                revision: index.active.clone().fixture("active revision"),
                folder: "saves".to_string(),
                file: file.to_string(),
            });
        };
        let captured = save(live.join("one.save"), vault("one.save"));
        assert_eq!(beside(&captured, "profile.dat").as_deref(), Some("captured"));
        assert_eq!(beside(&captured, "other.dat"), None);
        let place = "one.save, the newest in the profile's save set `main`";
        assert_eq!(captured.place(), place, "the save folder may hold no such file");
        // The path it is shown under says nothing: the live folder may be unknown.
        let in_slot = save(PathBuf::from("two.save"), vault("slot/two.save"));
        assert_eq!(beside(&in_slot, "profile.dat").as_deref(), Some("captured in the slot"));
        let live_save = save(live.join("one.save"), DefaultSaveOrigin::LiveRoot);
        assert_eq!(beside(&live_save, "Profile.dat").as_deref(), Some("played since"));
        assert_eq!(beside(&live_save, "other.dat"), None);
        assert!(live_save.place().starts_with(&live_save.path.display().to_string()));
        crate::test_support::remove_fixture_tree(&root);
    }
}
