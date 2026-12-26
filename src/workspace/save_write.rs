//! Writing an edited save to disk: a derived save never replaces a file, and an
//! edit in place replaces only the bytes that were read, after a verified backup.

use crate::prelude::{AppError, Path, PathBuf, fs, sha256_file, unix_now, write_bytes_atomic};
use super::content_identity::sha256_bytes;

/// The bytes an edit started from and where they came from.
#[derive(Clone, Copy)]
pub(crate) struct OpenedSave<'a>
{
    pub(crate) path: &'a Path,
    pub(crate) bytes: &'a [u8],
}

/// The copy of the original kept by an edit in place.
#[derive(Debug)]
pub(crate) struct SaveBackup
{
    pub(crate) path: PathBuf,
    pub(crate) sha256: String,
}

impl OpenedSave<'_>
{
    pub(crate) fn sha256(&self) -> String
    {
        return sha256_bytes(self.bytes);
    }

    /// Refuse to go on when the file no longer holds the opened bytes: the game
    /// or another program saved in the meantime.
    fn require_unchanged(&self) -> Result<(), AppError>
    {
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
    pub(crate) fn write_derived(&self, output: &Path, edited: &[u8]) -> Result<(), AppError>
    {
        refuse_existing(output)?;
        self.require_unchanged()?;
        write_bytes_atomic(output, edited)?;
        return Ok(());
    }

    /// Replace the opened save with `edited` at `destination`, which is the
    /// save itself or the new name an edit gives it. The original is copied to
    /// `backup_directory` first and the copy is checked.
    pub(crate) fn replace(
        &self,
        destination: &Path,
        edited: &[u8],
        backup_directory: Option<&Path>,
    ) -> Result<SaveBackup, AppError>
    {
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
        let directory = backup_directory.map_or_else(|| return default_backup_directory(self.path), Path::to_path_buf);
        let backup = self.back_up(&directory)?;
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
        return Ok(backup);
    }

    fn back_up(&self, directory: &Path) -> Result<SaveBackup, AppError>
    {
        fs::create_dir_all(directory).map_err(|err| {
            return AppError::Usage(format!("create backup directory {}: {err}", directory.display()));
        })?;
        let path = backup_path(self.path, directory);
        write_bytes_atomic(&path, self.bytes)?;
        let sha256 = sha256_file(&path)?;
        if sha256 != self.sha256()
        {
            return Err(AppError::Tool(format!(
                "the backup {} does not match the original save hash",
                path.display()
            )));
        }
        return Ok(SaveBackup { path, sha256 });
    }
}

/// The error for editing a save whose own checksum is already wrong. Writing it
/// would sign the damage as good.
pub(crate) fn damaged_save_error(path: &Path) -> AppError
{
    return AppError::Usage(format!(
        "{} does not match its own checksum, so it is damaged or was changed by another program; \
         nothing was written. Restore a good copy from its history or a backup and edit that",
        path.display()
    ));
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

fn default_backup_directory(source: &Path) -> PathBuf
{
    // Tests leave nothing in the player's own folder.
    if cfg!(test)
    {
        return crate::reporting::containing_directory(source).join("save-editor-backups");
    }
    let base = crate::settings::manager_config_directory()
        .unwrap_or_else(std::env::temp_dir);
    return base.join("save-editor-backups");
}

fn backup_path(source: &Path, directory: &Path) -> PathBuf
{
    let name = source.file_stem().unwrap_or_default().to_string_lossy();
    let extension = source
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    let stamp = unix_now();
    let mut candidate = directory.join(format!("{name}-{stamp}{extension}"));
    let mut counter = 1u32;
    while candidate.exists()
    {
        candidate = directory.join(format!("{name}-{stamp}-{counter}{extension}"));
        counter = counter.saturating_add(1);
    }
    return candidate;
}

#[cfg(test)]
mod tests
{
    use super::*;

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
        let opened = OpenedSave { path: &source, bytes: b"one" };
        assert!(opened.write_derived(&source, b"edited").is_err());
        assert!(opened.write_derived(&root.join(".").join("GTASAsf2.b"), b"edited").is_err());
        assert_eq!(fs::read(&source).expect("read source"), b"one");
        assert_eq!(fs::read(&other).expect("read other slot"), b"two");
        opened.write_derived(&root.join("new.b"), b"edited").expect("write a new file");
        fs::remove_dir_all(&root).expect("remove test folder");
    }

    #[test]
    fn an_edit_in_place_leaves_a_save_the_game_wrote_meanwhile()
    {
        let root = folder("in-place");
        let source = root.join("SGTA400");
        fs::write(&source, b"opened").expect("write source");
        let opened = OpenedSave { path: &source, bytes: b"opened" };
        fs::write(&source, b"the game saved").expect("the game saves");
        let backups = root.join("backups");
        assert!(opened.replace(&source, b"edited", Some(&backups)).is_err());
        assert_eq!(fs::read(&source).expect("read source"), b"the game saved");

        let opened = OpenedSave { path: &source, bytes: b"the game saved" };
        let backup = opened.replace(&source, b"edited", Some(&backups)).expect("edit in place");
        assert_eq!(fs::read(&source).expect("read source"), b"edited");
        assert_eq!(fs::read(&backup.path).expect("read backup"), b"the game saved");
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
        let opened = OpenedSave { path: &source, bytes: b"kept" };
        let refused = opened.replace(&source, b"edited", None).expect_err("read-only").to_string();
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
        let opened = OpenedSave { path: &source, bytes: b"one" };
        assert!(opened.replace(&taken, b"edited", Some(&root.join("backups"))).is_err());
        assert_eq!(fs::read(&taken).expect("read the taken name"), b"two");
        assert_eq!(fs::read(&source).expect("read source"), b"one");
        fs::remove_dir_all(&root).expect("remove test folder");
    }
}
