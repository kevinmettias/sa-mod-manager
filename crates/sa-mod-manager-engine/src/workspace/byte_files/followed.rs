//! Following the saves that a game writes: the next one is noticed, whether the game writes the same file again or a
//! new one beside it, and what it was before is kept to be compared with.

use super::{ByteFile, Stamp, cannot, kept_files_folder};
use crate::prelude::{AppError, Path, PathBuf, fs, write_bytes_atomic};

/// A save that the game has written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewSave
{
    pub path: PathBuf,
    /// A copy of the save before it.
    pub before: PathBuf,
}

/// The newest file with a certain ending in a folder.
pub struct SaveFollower
{
    folder: PathBuf,
    ending: String,
    path: PathBuf,
    stamp: Stamp,
    content: Vec<u8>,
    /// The copy that was made of the save before.
    copy: Option<PathBuf>,
    /// One that is newer, but was perhaps not written to its end when it was seen.
    seen: Option<(PathBuf, Stamp)>,
}

impl SaveFollower
{
    /// Follow the saves that begin with this one: those with its ending in its folder.
    pub fn of(file: &Path) -> Result<Self, AppError>
    {
        let folder = file.parent().filter(|folder| return !folder.as_os_str().is_empty()).map_or_else(|| return PathBuf::from("."), Path::to_path_buf);
        let ending = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let stamp = Stamp::of(file)?;
        let content = ByteFile::open(file)?.held_bytes()?.to_vec();
        return Ok(Self { folder, ending, path: file.to_path_buf(), stamp, content, copy: None, seen: None });
    }

    #[must_use]
    pub fn folder(&self) -> &Path
    {
        return &self.folder;
    }

    /// Look whether there is a newer save. It is given once it stays as it is from one look to the next, so look about
    /// once a second.
    pub fn look(&mut self) -> Result<Option<NewSave>, AppError>
    {
        let newest = self.newest()?.filter(|(path, stamp)| return *path != self.path || *stamp != self.stamp);
        let is_whole = newest.is_some() && newest == self.seen;
        self.seen = newest;
        let Some((path, stamp)) = self.seen.take_if(|_| return is_whole) else
        {
            return Ok(None);
        };
        // The game may still have it open, and then it is tried again the next time.
        let Ok(content) = fs::read(&path) else
        {
            return Ok(None);
        };
        // It keeps its name, by which a save is known whose layout a package has.
        let before = kept_files_folder(&path).join("followed").join(self.path.file_name().unwrap_or_default());
        if let Some(folder) = before.parent()
        {
            fs::create_dir_all(folder).map_err(|err| return cannot("create", folder, &err))?;
        }
        write_bytes_atomic(&before, &self.content)?;
        // Many games name each save anew, and the copies made here would pile up.
        if let Some(older) = self.copy.replace(before.clone()).filter(|older| return *older != before)
        {
            fs::remove_file(&older).map_err(|err| return cannot("remove", &older, &err))?;
        }
        (self.path, self.stamp, self.content) = (path.clone(), stamp, content);
        return Ok(Some(NewSave { path, before }));
    }

    fn newest(&self) -> Result<Option<(PathBuf, Stamp)>, AppError>
    {
        let entries = fs::read_dir(&self.folder).map_err(|err| return cannot("read", &self.folder, &err))?;
        let files = entries.filter_map(Result::ok).map(|entry| return entry.path()).filter(|path| {
            return path.is_file() && path.extension().unwrap_or_default().to_string_lossy().to_lowercase() == self.ending;
        });
        let newest = files.filter_map(|path| return Stamp::of(&path).ok().map(|stamp| return (path, stamp))).max_by_key(|(_, stamp)| return stamp.written);
        // An older one is left when the newest is deleted, and is no new save.
        return Ok(newest.filter(|(_, stamp)| return stamp.written >= self.stamp.written));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;
    use std::time::Duration;

    #[test]
    fn the_next_save_is_noticed_in_the_same_file_or_a_new_one()
    {
        let root = test_fixture_root("followed-saves");
        let write = |name: &str, content: &str| {
            // Two saves in one moment would have the same time.
            std::thread::sleep(Duration::from_millis(30));
            fs::write(root.join(name), content).expect("a save");
        };
        write("slot1.sav", "one");
        write("notes.txt", "no save");
        let mut follower = SaveFollower::of(&root.join("slot1.sav")).expect("followed");
        assert_eq!(follower.look().expect("looked"), None);
        write("slot1.sav", "two");
        assert_eq!(follower.look().expect("looked"), None, "it may not be whole yet");
        let new = follower.look().expect("looked").expect("a new save");
        assert_eq!((new.path, fs::read_to_string(&new.before).expect("kept")), (root.join("slot1.sav"), "one".to_string()));
        assert_eq!(follower.look().expect("looked"), None, "it is told once");
        write("slot2.SAV", "three");
        write("notes.txt", "still no save");
        follower.look().expect("looked");
        let new = follower.look().expect("looked").expect("a new save beside it");
        assert_eq!((new.path, fs::read_to_string(&new.before).expect("kept")), (root.join("slot2.SAV"), "two".to_string()));
        write("slot3.sav", "four");
        follower.look().expect("looked");
        let third = follower.look().expect("looked").expect("another");
        assert_eq!(third.before.file_name().and_then(|name| return name.to_str()), Some("slot2.SAV"), "by which a known save is known");
        assert!(!new.before.exists(), "only the last copy is kept");
        fs::remove_file(root.join("slot3.sav")).expect("deleted");
        fs::remove_file(root.join("slot2.SAV")).expect("deleted");
        follower.look().expect("looked");
        assert_eq!(follower.look().expect("looked"), None, "the older one is not new");
    }
}
