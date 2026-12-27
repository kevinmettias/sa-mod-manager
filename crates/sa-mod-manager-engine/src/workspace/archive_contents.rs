//! What an archive of a game holds, and changed copies of it.
//!
//! This works for every game whose package reads its archives: the plugin with
//! the `archive_format` operation says what an archive holds and how a changed
//! copy is put together, and `archive_format` writes and checks that copy. The
//! archive itself is only read.

use super::archive_format::{ArchiveEdit, ArchiveReader, ListedEntry};
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::capabilities::{PluginOperation, PluginScope, require_operation_plugin};
use crate::prelude::*;
use std::io::{Read, Seek, SeekFrom, Write};

/// One file an archive holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ArchiveEntry
{
    pub name: String,
    /// Where its stored bytes start in the archive.
    pub offset: u64,
    /// How many bytes are stored for it.
    pub bytes: u64,
    /// Whether those bytes are compressed or encrypted, and not the file itself.
    pub packed: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArchiveInfo
{
    pub file: String,
    pub file_bytes: u64,
    pub entries: usize,
    pub total_entry_bytes: u64,
    /// What is wrong with the archive, as its plugin tells it.
    pub problems: Vec<String>,
    /// How many entries have the filter in their name.
    pub matched: usize,
    pub listed: usize,
    pub filter: Option<String>,
    pub sample: Vec<ArchiveEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ArchiveVerification
{
    pub file: String,
    pub file_bytes: u64,
    pub entries: usize,
    pub valid: bool,
    pub problems: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ExtractedEntry
{
    pub source: String,
    pub output: String,
    pub entry: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct WrittenEntry
{
    pub source: String,
    pub output: String,
    pub source_sha256: String,
    pub output_sha256: String,
    pub entry: String,
    /// Whether the archive had the entry, rather than getting a new one.
    pub replaced: bool,
    pub entries: usize,
    pub payload_bytes: u64,
    pub payload_sha256: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct RemovedEntry
{
    pub source: String,
    pub output: String,
    pub source_sha256: String,
    pub output_sha256: String,
    pub entry: String,
    /// How many entries are left.
    pub entries: usize,
}

/// The plugin that reads `archive`: of the game installed at `game`, or of the
/// game the archive belongs to when none is named.
fn archive_plugin(archive: &Path, game: Option<&Path>) -> Result<ExternalPluginSpec, AppError>
{
    return require_operation_plugin(
        PluginScope::for_archive(archive, game),
        PluginOperation::ArchiveFormat,
        "a reader for this archive",
    );
}

/// What `path` holds: at most `limit` entries, of those with `filter` in their
/// name when there is one.
pub fn inspect_archive(
    path: &Path,
    game: Option<&Path>,
    limit: usize,
    filter: Option<&str>,
) -> Result<ArchiveInfo, AppError>
{
    let plugin = archive_plugin(path, game)?;
    let listing = ArchiveReader::with_plugin(&plugin).listing(path)?;
    let wanted = filter.map(str::to_ascii_lowercase);
    let matching: Vec<&ListedEntry> = listing
        .entries
        .iter()
        .filter(|entry| {
            return wanted
                .as_ref()
                .is_none_or(|wanted| return entry.name.to_ascii_lowercase().contains(wanted));
        })
        .collect();
    let sample: Vec<ArchiveEntry> = matching
        .iter()
        .take(limit)
        .map(|entry| {
            return ArchiveEntry {
                name: entry.name.clone(),
                offset: entry.offset,
                bytes: entry.length,
                packed: entry.packed,
            };
        })
        .collect();
    return Ok(ArchiveInfo {
        file: path_text(path),
        file_bytes: file_bytes(path)?,
        entries: listing.entries.len(),
        total_entry_bytes: listing
            .entries
            .iter()
            .fold(0, |total: u64, entry| return total.saturating_add(entry.length)),
        problems: listing.problems,
        matched: matching.len(),
        listed: sample.len(),
        filter: filter.map(str::to_string),
        sample,
    });
}

/// Whether `path` is a sound archive, and what is wrong when it is not.
pub fn verify_archive(path: &Path, game: Option<&Path>) -> Result<ArchiveVerification, AppError>
{
    let plugin = archive_plugin(path, game)?;
    let reader = ArchiveReader::with_plugin(&plugin);
    let listing = reader.listing(path)?;
    let mut problems = listing.problems;
    if problems.is_empty()
        && let Err(error) = reader.list(path)
    {
        problems.push(error.to_string());
    }
    return Ok(ArchiveVerification {
        file: path_text(path),
        file_bytes: file_bytes(path)?,
        entries: listing.entries.len(),
        valid: problems.is_empty(),
        problems,
    });
}

/// Copy one entry of `source` to `output`, a new file.
pub fn extract_archive_entry(
    source: &Path,
    game: Option<&Path>,
    entry_name: &str,
    output: &Path,
) -> Result<ExtractedEntry, AppError>
{
    let plugin = archive_plugin(source, game)?;
    let entries = ArchiveReader::with_plugin(&plugin).list(source)?;
    let entry = named(&entries, entry_name, source)?;
    if entry.packed
    {
        return Err(AppError::Usage(format!(
            "`{}` is stored compressed or encrypted in {}; only a tool that unpacks this format can take it out",
            entry.name,
            source.display()
        )));
    }
    let output = new_output_path(source, output)?;
    write_new(&output, |staged| return copy_stored_bytes(source, entry, staged))?;
    return Ok(ExtractedEntry {
        source: path_text(source),
        sha256: sha256(&output)?,
        output: path_text(&output),
        entry: entry.name.clone(),
        bytes: entry.length,
    });
}

/// Write a copy of `source` to `output` whose entry `entry_name` holds the file
/// at `payload`. An entry the archive does not have is added.
pub fn replace_archive_entry(
    source: &Path,
    game: Option<&Path>,
    entry_name: &str,
    payload: &Path,
    output: &Path,
) -> Result<WrittenEntry, AppError>
{
    let plugin = archive_plugin(source, game)?;
    let reader = ArchiveReader::with_plugin(&plugin);
    let output = new_output_path(source, output)?;
    let payload_sha256 = sha256(payload)?;
    let source_sha256 = sha256(source)?;
    let edit = ArchiveEdit { entry: entry_name, payload };
    let mut entries = 0;
    let mut written = None;
    write_new(&output, |staged| {
        let rewritten = reader.write_edited(source, &[edit], staged)?;
        entries = rewritten.entries;
        written = rewritten.edited.into_iter().next();
        return refuse_changed_source(source, &source_sha256);
    })?;
    let written = written.ok_or_else(|| return AppError::Tool("the archive was written without its new entry".to_string()))?;
    return Ok(WrittenEntry {
        source: path_text(source),
        output_sha256: sha256(&output)?,
        output: path_text(&output),
        source_sha256,
        entry: written.entry,
        replaced: written.replaced,
        entries,
        payload_bytes: file_bytes(payload)?,
        payload_sha256,
    });
}

/// Write a copy of `source` to `output` without the entry `entry_name`.
pub fn remove_archive_entry(
    source: &Path,
    game: Option<&Path>,
    entry_name: &str,
    output: &Path,
) -> Result<RemovedEntry, AppError>
{
    let plugin = archive_plugin(source, game)?;
    let reader = ArchiveReader::with_plugin(&plugin);
    let before = reader.list(source)?;
    let entry = named(&before, entry_name, source)?;
    let output = new_output_path(source, output)?;
    let source_sha256 = sha256(source)?;
    let mut entries = 0;
    write_new(&output, |staged| {
        entries = reader.write_without(source, &before, entry, staged)?;
        return refuse_changed_source(source, &source_sha256);
    })?;
    return Ok(RemovedEntry {
        source: path_text(source),
        output_sha256: sha256(&output)?,
        output: path_text(&output),
        source_sha256,
        entry: entry.name.clone(),
        entries,
    });
}

/// The entry called `name`, compared as the games do: without case.
fn named<'a>(entries: &'a [ListedEntry], name: &str, archive: &Path) -> Result<&'a ListedEntry, AppError>
{
    return entries
        .iter()
        .find(|entry| return entry.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| return AppError::Usage(format!("{} holds no entry `{name}`", archive.display())));
}

/// The full path of a file to write, which must not exist yet: these commands
/// never write over anything.
fn new_output_path(source: &Path, output: &Path) -> Result<PathBuf, AppError>
{
    let output = std::path::absolute(output).with_context(|| format!("resolve {}", output.display()))?;
    if output.exists()
    {
        return Err(AppError::Usage(format!("{} already exists; choose a new file", output.display())));
    }
    let folder = crate::reporting::containing_directory(&output);
    if !folder.is_dir()
    {
        return Err(AppError::Usage(format!(
            "the folder {} for the copy of {} does not exist",
            folder.display(),
            source.display()
        )));
    }
    return Ok(output);
}

/// Write `output` through a file beside it, so a failure leaves nothing that
/// looks finished.
fn write_new(output: &Path, write: impl FnOnce(&Path) -> Result<(), AppError>) -> Result<(), AppError>
{
    let name = output.file_name().map(|name| return name.to_string_lossy().to_string()).unwrap_or_default();
    // The format goes by the ending of a file's name, so the ending stays.
    let staged = output.with_file_name(format!(".{}-{}-{name}", std::process::id(), unix_now()));
    let written = write(&staged).and_then(|()| {
        return fs::rename(&staged, output).with_context(|| format!("write {}", output.display()));
    });
    if written.is_err()
        && staged.exists()
        && let Err(error) = fs::remove_file(&staged)
    {
        log_warn!("could not remove the unfinished {}: {error}", staged.display());
    }
    return written;
}

fn copy_stored_bytes(source: &Path, entry: &ListedEntry, staged: &Path) -> Result<(), AppError>
{
    let describe = || return format!("copy `{}` out of {}", entry.name, source.display());
    let mut input = fs::File::open(source).with_context(describe)?;
    input.seek(SeekFrom::Start(entry.offset)).with_context(describe)?;
    let mut output = fs::OpenOptions::new().write(true).create_new(true).open(staged).with_context(describe)?;
    let copied = std::io::copy(&mut input.take(entry.length), &mut output).with_context(describe)?;
    if copied != entry.length
    {
        return Err(AppError::Tool(format!("{} ends inside `{}`", source.display(), entry.name)));
    }
    output.flush().with_context(describe)?;
    return output.sync_all().with_context(describe);
}

fn refuse_changed_source(source: &Path, sha256_before: &str) -> Result<(), AppError>
{
    if sha256(source)? != sha256_before
    {
        return Err(AppError::Tool(format!(
            "{} changed while the copy was written; the copy was discarded",
            source.display()
        )));
    }
    return Ok(());
}

fn sha256(path: &Path) -> Result<String, AppError>
{
    return sa_mod_manager_content_identity::sha256_file(path).with_context(|| format!("hash {}", path.display()));
}

fn file_bytes(path: &Path) -> Result<u64, AppError>
{
    return Ok(fs::metadata(path).with_context(|| format!("read {}", path.display()))?.len());
}

fn path_text(path: &Path) -> String
{
    return path.to_string_lossy().to_string();
}

#[cfg(test)]
mod tests;
