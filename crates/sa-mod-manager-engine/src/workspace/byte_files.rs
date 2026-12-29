//! Any file as bytes that can be changed: opened as a document, written back with a copy of what was
//! there, and with the names a package has for the places of a save.

use crate::capabilities::package_store::platform_packages;
use crate::capabilities::raw_view::raw_view_for_save;
use crate::capabilities::save_layout::annotated::AnnotatedLayout;
use crate::capabilities::save_layout::unique_package_layout;
use crate::prelude::{AppError, Path, PathBuf, fs};
use sa_mod_manager_byte_editing::document::Document;
use sa_mod_manager_byte_editing::checksum_rule::ChecksumRule;
use sa_mod_manager_byte_editing::source::{ByteSource, FileBytes};
use sa_mod_manager_byte_editing::text_table::TextTable;
use std::time::SystemTime;
pub use self::followed::{NewSave, SaveFollower};
pub use self::inner::take_out_files;
pub use self::kept_edits::{KeptEdits, keep_edits_in_profile};
pub use self::many_files::{FileGroup, FoundInFile, FoundInFiles, FoundPlace, files_of_folder, files_of_mods, find_in_files, name_insides};
pub use self::named_lists::named_lists;
pub use self::notes::{ByteNote, NotedColumn, NotedList, noted_lists, notes_of, put_list, put_note, remove_note};
pub use self::packed_part::{UnpackedFrom, packed_part_at, put_part_back, repack_part, take_key_off, told_lengths, unpack_part};
pub use self::recent::{recent_files, remember_opened};
pub use self::parts::{join_files, parts_after, split_file};
pub use self::scripts::{keep_made_files, name_of_made, script_options};
use super::content_identity::sha256_bytes;
use super::save_write::OpenedSave;
use super::save_write::backup_folder_of;
use super::save_write::edit_log::edits_of;

mod followed;
mod kept_checksum;
mod kept_edits;
mod inner;
mod many_files;
mod named_lists;
mod notes;
mod packed_part;
mod parts;
mod recent;
mod scripts;
mod stretches;
#[cfg(test)]
mod tests;

/// A file up to this size is held in memory and written whole. A larger one is read where it is
/// looked at, and only what changed is written.
const MOST_IN_MEMORY: u64 = 128 * 1024 * 1024;

/// The content of a file, as the document over it reads it.
pub enum HeldBytes
{
    Memory(Vec<u8>),
    File(FileBytes),
}

impl ByteSource for HeldBytes
{
    fn end(&self) -> u64
    {
        return match self
        {
            Self::Memory(bytes) => bytes.end(),
            Self::File(file) => file.end(),
        };
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        return match self
        {
            Self::Memory(bytes) => bytes.read(at, into),
            Self::File(file) => file.read(at, into),
        };
    }
}

/// How a file looked when it was read, to see whether another program wrote it since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp
{
    length: u64,
    written: Option<SystemTime>,
}

impl Stamp
{
    fn of(path: &Path) -> Result<Self, AppError>
    {
        let known = fs::metadata(path).map_err(|err| return cannot("read", path, &err))?;
        return Ok(Self { length: known.len(), written: known.modified().ok() });
    }
}

/// An opened file and the changes to it that are not written yet.
pub struct ByteFile
{
    path: PathBuf,
    pub document: Document<HeldBytes>,
    stamp: Stamp,
    /// What the last write left on the disk, when it is not what the document started from.
    written: Option<Vec<u8>>,
    /// How it keeps its checksum, when somebody found that out.
    rule: Option<ChecksumRule>,
}

/// What a write left behind.
#[derive(Clone, Debug)]
pub struct WrittenBytes
{
    /// The copy of the file as it was, or the record of the bytes that were changed in it.
    pub backup: String,
}

/// Read a table of the letters of a game.
pub fn read_text_table(path: &Path) -> Result<TextTable, AppError>
{
    let bytes = fs::read(path).map_err(|err| return cannot("read", path, &err))?;
    return TextTable::parse(&String::from_utf8_lossy(&bytes)).map_err(|why| return AppError::Usage(format!("{}: {why}", path.display())));
}

fn cannot(act: &str, path: &Path, why: &dyn std::fmt::Display) -> AppError
{
    return AppError::Usage(format!("cannot {act} {}: {why}", path.display()));
}

impl ByteFile
{
    pub fn open(path: &Path) -> Result<Self, AppError>
    {
        return Self::open_holding(path, MOST_IN_MEMORY);
    }

    fn open_holding(path: &Path, most_in_memory: u64) -> Result<Self, AppError>
    {
        if !path.is_file()
        {
            return Err(AppError::Usage(format!("{} is not a file", path.display())));
        }
        let stamp = Stamp::of(path)?;
        let held = if stamp.length <= most_in_memory
        {
            HeldBytes::Memory(fs::read(path).map_err(|err| return cannot("read", path, &err))?)
        }
        else
        {
            HeldBytes::File(FileBytes::open(path).map_err(|err| return cannot("read", path, &err))?)
        };
        return Ok(Self { path: path.to_path_buf(), document: Document::new(held), stamp, written: None, rule: None });
    }

    pub fn path(&self) -> &Path
    {
        return &self.path;
    }

    /// Whether another program wrote the file since it was read here.
    pub fn was_changed_elsewhere(&self) -> bool
    {
        return Stamp::of(&self.path).ok() != Some(self.stamp);
    }

    /// Write the changes into the file. What was there is kept first, and the result is read back.
    pub fn write(&mut self, reason: &str) -> Result<WrittenBytes, AppError>
    {
        if self.was_changed_elsewhere()
        {
            return Err(AppError::Usage(format!(
                "{} was written by another program since it was opened; open it again, or write the changes to a new file",
                self.path.display()
            )));
        }
        let HeldBytes::Memory(original) = self.document.original() else
        {
            return self.write_stretches();
        };
        let edited = self.content()?;
        let before = self.written.as_ref().unwrap_or(original);
        let opened = OpenedSave::file(&self.path, before);
        let folder = if is_save(&self.path, before) { None } else { Some(kept_files_folder(&self.path)) };
        let written = opened.replace(&self.path, &edited, folder.as_deref(), reason)?;
        self.stamp = Stamp::of(&self.path)?;
        self.written = Some(edited);
        self.document.mark_written();
        return Ok(WrittenBytes { backup: written.backup.map(|backup| return backup.place).unwrap_or_default() });
    }

    /// The whole content with the changes.
    fn content(&self) -> Result<Vec<u8>, AppError>
    {
        let mut edited = Vec::new();
        self.document.write_to(&mut edited).map_err(|err| return cannot("read", &self.path, &err))?;
        return Ok(edited);
    }

    fn write_stretches(&mut self) -> Result<WrittenBytes, AppError>
    {
        if !self.document.keeps_places()
        {
            return Err(AppError::Usage(format!(
                "{} is too large to move its bytes in place; write the changes to a new file",
                self.path.display()
            )));
        }
        let record = stretches::write(&self.path, &self.document, &kept_files_folder(&self.path))?;
        self.document = Self::open(&self.path)?.document;
        self.stamp = Stamp::of(&self.path)?;
        return Ok(WrittenBytes { backup: record.display().to_string() });
    }

    /// Write the content with the changes to a file that is not there yet.
    pub fn write_copy(&self, path: &Path) -> Result<(), AppError>
    {
        let file = fs::OpenOptions::new().write(true).create_new(true).open(path);
        let mut file = file.map_err(|err| return cannot("create", path, &err))?;
        self.document.write_to(&mut file).map_err(|err| return cannot("write", path, &err))?;
        return file.sync_all().map_err(|err| return cannot("write", path, &err));
    }

    /// The names a package has for the places of this file, when it is a save that one knows and
    /// that is stored as it is read.
    pub fn save_fields(&self) -> Option<AnnotatedLayout>
    {
        let bytes = self.content().ok().filter(|_| return matches!(self.document.original(), HeldBytes::Memory(_)))?;
        return save_fields(&self.path, &bytes);
    }
}

fn save_fields(path: &Path, bytes: &[u8]) -> Option<AnnotatedLayout>
{
    let packages = platform_packages()?;
    let name = path.file_name()?.to_string_lossy();
    let (_, layout) = unique_package_layout(&packages, &name, bytes.end()).ok()??;
    // The places of a packed save are those in its unpacked form, not in the file.
    if layout.match_file(&name, bytes.end())?.is_decoded()
    {
        return None;
    }
    let annotated = raw_view_for_save(path, bytes).ok()?.annotated;
    return Some(annotated).filter(|annotated| return annotated.package.is_some());
}

fn is_save(path: &Path, bytes: &[u8]) -> bool
{
    return save_fields(path, bytes).is_some();
}

/// Where the copies of files that are no saves are kept.
fn kept_files_folder(path: &Path) -> PathBuf
{
    let saves = backup_folder_of(path);
    return saves.with_file_name("edited-files");
}

/// Take the last edit of the file back that this program made. Returns what it was.
pub fn take_back_edit(path: &Path) -> Result<String, AppError>
{
    if let Some(record) = stretches::last_of(path, &kept_files_folder(path))
    {
        stretches::take_back(&record)?;
        return Ok("the changed bytes".to_string());
    }
    let last = edits_of(path).pop();
    let last = last.ok_or_else(|| return AppError::Usage(format!("no edit of {} is known", path.display())))?;
    let now = fs::read(path).map_err(|err| return cannot("read", path, &err))?;
    if sha256_bytes(&now) != last.record.after_sha256
    {
        return Err(AppError::Usage(format!(
            "{} was changed since its last edit; the copy from before the edit is {}",
            path.display(),
            last.before.map_or_else(|| return "gone".to_string(), |before| return before.display().to_string())
        )));
    }
    let before = last.before.ok_or_else(|| return AppError::Usage("the copy from before the edit is gone".to_string()))?;
    let bytes = fs::read(&before).map_err(|err| return cannot("read", &before, &err))?;
    let folder = if is_save(path, &now) { None } else { Some(kept_files_folder(path)) };
    let reason = format!("taken back: {}", last.record.reason);
    OpenedSave::file(path, &now).replace(path, &bytes, folder.as_deref(), &reason)?;
    return Ok(last.record.reason);
}
