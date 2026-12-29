//! Where a save is read from: a file, or a save set's own copy.

use crate::prelude::{AppError, Path, PathBuf, fs};
use crate::workspace::save_editing::beside::read_beside_file;
use crate::workspace::save_sets::SetSave;
use super::modified_unix;

/// Where a save is read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SavePlace
{
    File(PathBuf),
    /// A save set's own copy.
    InSet(SetSave),
}

impl From<PathBuf> for SavePlace
{
    fn from(path: PathBuf) -> Self
    {
        return Self::File(path);
    }
}

impl From<SetSave> for SavePlace
{
    fn from(save: SetSave) -> Self
    {
        return Self::InSet(save);
    }
}

impl SavePlace
{
    /// Where it is, in words.
    pub fn describe(&self) -> String
    {
        return match self
        {
            Self::File(path) => path.display().to_string(),
            Self::InSet(save) => save.place(),
        };
    }

    /// The same for a line with little room: of a save set its name says enough, and
    /// the number of the revision tells a player nothing.
    pub fn in_short(&self) -> String
    {
        return match self
        {
            Self::File(path) => path.display().to_string(),
            Self::InSet(save) => format!("{} in the save set \u{201c}{}\u{201d}", save.file_name(), save.set),
        };
    }

    /// The path that names the save: its file, or what its set calls it.
    pub fn path(&self) -> PathBuf
    {
        return match self
        {
            Self::File(path) => path.clone(),
            Self::InSet(save) => PathBuf::from(save.file_name()),
        };
    }

    pub fn file_name(&self) -> String
    {
        return match self
        {
            Self::File(path) => path.file_name().map(|name| return name.to_string_lossy().into_owned()).unwrap_or_default(),
            Self::InSet(save) => save.file_name().to_string(),
        };
    }

    /// Its path in the save folder it comes from, as far as that is known.
    pub(super) fn slot(&self) -> String
    {
        return match self
        {
            Self::File(_) => self.file_name(),
            Self::InSet(save) => save.file.clone(),
        };
    }

    pub fn read(&self) -> Result<Vec<u8>, AppError>
    {
        return match self
        {
            Self::File(path) => fs::read(path)
                .map_err(|err| return AppError::Usage(format!("The save {} cannot be read: {err}", path.display()))),
            Self::InSet(save) => save.read(),
        };
    }

    /// The file `name` that was beside the save, such as the profile a game
    /// keeps there.
    pub fn read_beside(&self, name: &str) -> Result<Option<Vec<u8>>, AppError>
    {
        return match self
        {
            Self::File(path) => read_beside_file(path, name),
            Self::InSet(save) => save.read_beside(name),
        };
    }

    /// When its file was written, in seconds since 1970. A save set has the time of its
    /// saves in its history.
    pub fn file_written_unix(&self) -> Option<u64>
    {
        return self.as_file().and_then(|path| return fs::metadata(path).ok()).map(|metadata| return modified_unix(&metadata));
    }

    /// The file on disk, for a save that is one.
    pub fn as_file(&self) -> Option<&Path>
    {
        return match self
        {
            Self::File(path) => Some(path),
            Self::InSet(_) => None,
        };
    }
}
