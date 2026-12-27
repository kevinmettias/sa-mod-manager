//! Writing an edited save to disk: a derived save never replaces a file, and an
//! edit in place replaces only the bytes that were read, after a verified backup.

use crate::prelude::{AppError, Path, fs, sha256_file, write_bytes_atomic};
use crate::capabilities::save_sheet::sheet_of_package;
use super::content_identity::sha256_bytes;
use super::save_editing::running_session::running_session_error;
use super::save_session::is_in_play;
use super::save_sets::SetSave;

pub(crate) mod edit_log;

/// The bytes an edit started from and where they came from.
#[derive(Clone, Copy)]
pub struct OpenedSave<'a>
{
    pub path: &'a Path,
    pub bytes: &'a [u8],
    /// The save set the bytes came from. `path` is then only where the save
    /// lies while its set is played: the file there may be another set's.
    pub in_set: Option<&'a SetSave>,
}

/// The original kept by an edit in place.
#[derive(Debug)]
pub struct SaveBackup
{
    /// The file, or the revision of the save set, that has it.
    pub place: String,
    pub sha256: String,
}

/// An edited save after it was written.
#[derive(Debug)]
pub struct WrittenSave
{
    /// The file, or the revision of the save set, it is in.
    pub place: String,
    /// What is there now, read back.
    pub bytes: Vec<u8>,
    pub backup: Option<SaveBackup>,
    pub in_set: Option<SetSave>,
}

impl WrittenSave
{
    fn file(path: &Path, backup: Option<SaveBackup>) -> Result<Self, AppError>
    {
        let bytes = fs::read(path)
            .map_err(|err| return AppError::Usage(format!("read written save {}: {err}", path.display())))?;
        return Ok(Self { place: path.display().to_string(), bytes, backup, in_set: None });
    }

    pub fn sha256(&self) -> String
    {
        return sha256_bytes(&self.bytes);
    }
}

impl<'a> OpenedSave<'a>
{
    /// A save read from a file.
    pub fn file(path: &'a Path, bytes: &'a [u8]) -> Self
    {
        return Self { path, bytes, in_set: None };
    }

    pub fn sha256(&self) -> String
    {
        return sha256_bytes(self.bytes);
    }

    /// Where the bytes came from, in words.
    pub fn place(&self) -> String
    {
        return self.in_set.map_or_else(|| return self.path.display().to_string(), SetSave::place);
    }

    /// Refuse to go on when the file no longer holds the opened bytes: the game
    /// or another program saved in the meantime.
    fn require_unchanged(&self) -> Result<(), AppError>
    {
        if self.in_set.is_some()
        {
            // A revision never changes once it is stored.
            return Ok(());
        }
        if sha256_file(self.path)? != self.sha256()
        {
            return Err(AppError::Tool(format!(
                "{} changed after it was opened, so nothing was written; open it again and repeat the edit",
                self.path.display()
            )));
        }
        return Ok(());
    }

    /// Write an edited copy to `output`, which must not exist yet: neither the
    /// opened save nor another slot is ever overwritten.
    pub fn write_derived(&self, output: &Path, edited: &[u8], reason: &str) -> Result<WrittenSave, AppError>
    {
        refuse_existing(output)?;
        refuse_save_in_play(output)?;
        self.require_unchanged()?;
        write_bytes_atomic(output, edited)?;
        edit_log::note_copy(self.path, self.sha256(), output, edited, reason);
        return WrittenSave::file(output, None);
    }

    /// Replace the opened save with `edited` at `destination`, which is the
    /// save itself or the new name an edit gives it. The original is copied to
    /// `backup_directory` first and the copy is checked. A save of a save set is
    /// replaced in the set instead, by a revision that says `reason`.
    pub fn replace(
        &self,
        destination: &Path,
        edited: &[u8],
        backup_directory: Option<&Path>,
        reason: &str,
    ) -> Result<WrittenSave, AppError>
    {
        if let Some(save) = self.in_set
        {
            let file_name = destination.file_name().map(|name| return name.to_string_lossy().into_owned());
            let written = save.replace(file_name.as_deref().unwrap_or(save.file_name()), edited, reason)?;
            return Ok(WrittenSave {
                place: written.place(),
                bytes: written.read()?,
                backup: Some(SaveBackup { place: save.place(), sha256: self.sha256() }),
                in_set: Some(written),
            });
        }
        refuse_save_in_play(destination)?;
        if fs::metadata(self.path)?.permissions().readonly()
        {
            return Err(AppError::Usage(format!(
                "{} is marked read-only, so it was left as it is; clear that in the file's properties, or write the edit to a new file",
                self.path.display()
            )));
        }
        let is_renamed = destination != self.path;
        if is_renamed
        {
            refuse_existing(destination)?;
        }
        let backup = edit_log::keep(self, destination, edited, backup_directory, reason)?;
        // Checked last, so that a save the game wrote while the edit was
        // prepared is not replaced: the backup would not hold it.
        self.require_unchanged()?;
        write_bytes_atomic(destination, edited)?;
        if is_renamed
        {
            fs::remove_file(self.path).map_err(|err| {
                return AppError::Usage(format!("remove original save {}: {err}", self.path.display()));
            })?;
        }
        return WrittenSave::file(destination, Some(backup));
    }
}

/// How many addresses the reason of an edit names.
const NAMED_EDITS: usize = 4;

/// Why a save set has a revision that an edit made: the values it set, by the
/// names the save's `package` has for them.
pub(crate) fn edit_reason<'e>(package: Option<&str>, addresses: impl Iterator<Item = &'e str>) -> String
{
    // Without the names the addresses tell it, too.
    let sheet = package.and_then(|package| return sheet_of_package(package).ok().flatten()).unwrap_or_default();
    let mut names: Vec<String> = Vec::new();
    for address in addresses
    {
        let name = sheet.called(address).unwrap_or_else(|| return address.to_string());
        if !names.contains(&name)
        {
            names.push(name);
        }
    }
    let named = names.iter().take(NAMED_EDITS).map(String::as_str).collect::<Vec<_>>().join(", ");
    let more = names.len().saturating_sub(NAMED_EDITS);
    return if more == 0 { format!("edited: {named}") } else { format!("edited: {named} and {more} more") };
}

/// The error for editing a save that already does not match itself. Writing it
/// would sign the damage as good.
pub(crate) fn damaged_save_error(path: &Path) -> AppError
{
    return AppError::Usage(format!(
        "{} does not match its own checksum or length, so it is damaged or was changed by another program; \
         nothing was written. Restore a good copy from its history or a backup and edit that",
        path.display()
    ));
}

/// Refuse to write into a save folder while a session of any game plays in it.
/// The game goes on from what it has loaded, and would write over the edit.
pub(crate) fn refuse_save_in_play(save: &Path) -> Result<(), AppError>
{
    return if is_in_play(save) { Err(running_session_error(save)) } else { Ok(()) };
}

pub(crate) fn refuse_existing(output: &Path) -> Result<(), AppError>
{
    if output.symlink_metadata().is_ok()
    {
        return Err(AppError::Usage(format!(
            "{} already exists; refusing to overwrite it. Choose a new file name",
            output.display()
        )));
    }
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::PathBuf;

    fn folder(name: &str) -> PathBuf
    {
        let root = std::env::temp_dir().join(format!("sa-mod-manager-save-write-{name}-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create test folder");
        return root;
    }

    #[test]
    fn a_derived_save_never_replaces_the_source_or_another_slot()
    {
        let root = folder("derived");
        let (source, other) = (root.join("GTASAsf1.b"), root.join("GTASAsf2.b"));
        fs::write(&source, b"one").expect("write source");
        fs::write(&other, b"two").expect("write other slot");
        let opened = OpenedSave::file(&source, b"one");
        assert!(opened.write_derived(&source, b"edited", "test").is_err());
        assert!(opened.write_derived(&root.join(".").join("GTASAsf2.b"), b"edited", "test").is_err());
        assert_eq!(fs::read(&source).expect("read source"), b"one");
        assert_eq!(fs::read(&other).expect("read other slot"), b"two");
        opened.write_derived(&root.join("new.b"), b"edited", "test").expect("write a new file");
        fs::remove_dir_all(&root).expect("remove test folder");
    }

    #[test]
    fn the_reason_of_an_edit_names_a_few_values()
    {
        assert_eq!(edit_reason(None, ["player.cash"].into_iter()), "edited: player.cash");
        assert_eq!(edit_reason(None, ["a", "b", "c", "d", "e", "f"].into_iter()), "edited: a, b, c, d and 2 more");
    }

    #[test]
    fn an_edit_in_place_leaves_a_save_the_game_wrote_meanwhile()
    {
        let root = folder("in-place");
        let source = root.join("SGTA400");
        fs::write(&source, b"opened").expect("write source");
        let opened = OpenedSave::file(&source, b"opened");
        fs::write(&source, b"the game saved").expect("the game saves");
        let backups = root.join("backups");
        assert!(opened.replace(&source, b"edited", Some(&backups), "test").is_err());
        assert_eq!(fs::read(&source).expect("read source"), b"the game saved");

        let opened = OpenedSave::file(&source, b"the game saved");
        let written = opened.replace(&source, b"edited", Some(&backups), "test").expect("edit in place");
        assert_eq!(fs::read(&source).expect("read source"), b"edited");
        assert_eq!(written.bytes, b"edited");
        let backup = written.backup.expect("an edit in place keeps the original");
        assert_eq!(fs::read(&backup.place).expect("read backup"), b"the game saved");
        fs::remove_dir_all(&root).expect("remove test folder");
    }

    #[test]
    fn an_edit_in_place_leaves_a_read_only_save()
    {
        let root = folder("read-only");
        let source = root.join("SGTA400");
        fs::write(&source, b"kept").expect("write source");
        let mut permissions = fs::metadata(&source).expect("read attributes").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&source, permissions).expect("mark read-only");
        let opened = OpenedSave::file(&source, b"kept");
        let refused = opened.replace(&source, b"edited", None, "test").expect_err("read-only").to_string();
        assert!(refused.contains("read-only"), "{refused}");
        assert_eq!(fs::read(&source).expect("read source"), b"kept");
        sa_mod_manager_file_system::clear_read_only(&source).expect("clear read-only");
        fs::remove_dir_all(&root).expect("remove test folder");
    }

    #[test]
    fn an_edit_that_renames_a_save_does_not_replace_another()
    {
        let root = folder("rename");
        let (source, taken) = (root.join("save 1"), root.join("save 2"));
        fs::write(&source, b"one").expect("write source");
        fs::write(&taken, b"two").expect("write the taken name");
        let opened = OpenedSave::file(&source, b"one");
        assert!(opened.replace(&taken, b"edited", Some(&root.join("backups")), "test").is_err());
        assert_eq!(fs::read(&taken).expect("read the taken name"), b"two");
        assert_eq!(fs::read(&source).expect("read source"), b"one");
        fs::remove_dir_all(&root).expect("remove test folder");
    }
}
