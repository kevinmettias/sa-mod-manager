//! Editing a save: apply address edits, refresh the checksum, verify the
//! result, and write either in place (after a verified automatic backup) or to
//! a separate derived file.

use crate::prelude::*;
use std::path::{Path, PathBuf};

use super::address::{ResolvedField, resolve};
use super::garage_vehicles::with_their_vehicles;
use super::layout::{CHECKSUM_OFFSET, SaSaveFile, additive_checksum};
use super::rebuild::structural_edit;

/// One field that changed during an edit.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EditChange
{
    pub address: String,
    pub old: String,
    pub new: String,
}

/// The report of an edit: where it wrote, the backup (for in-place edits) and
/// every changed address.
#[derive(Clone, Debug, Serialize)]
pub struct EditReport
{
    pub source: String,
    pub source_sha256: String,
    pub output: String,
    pub output_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup_sha256: Option<String>,
    pub checksum_ok: bool,
    pub changes: Vec<EditChange>,
    pub notes: Vec<String>,
}

impl ResolvedField
{
    /// Write one new string value; returns the previous display text.
    pub fn apply(&self, bytes: &mut [u8], text: &str) -> Result<String, AppError>
    {
        return self.write(bytes, text);
    }
}

fn resolve_all(
    save: &SaSaveFile,
    edits: &[(String, String)],
) -> Result<Vec<(ResolvedField, String)>, AppError>
{
    let mut resolved = Vec::new();
    for (address, value) in edits
    {
        resolved.push((resolve(save, address)?, value.clone()));
    }
    return Ok(resolved);
}

/// Refresh the additive checksum field after an edit.
pub fn refresh_checksum(bytes: &mut [u8]) -> Result<(), AppError>
{
    let sum = additive_checksum(bytes);
    let Some(slot) = bytes.get_mut(CHECKSUM_OFFSET..CHECKSUM_OFFSET.saturating_add(4)) else {
        return Err(AppError::Usage("the save has no checksum field".to_string()));
    };
    slot.copy_from_slice(&sum.to_le_bytes());
    return Ok(());
}

/// Apply edits to parsed save bytes, refresh the checksum, and verify the
/// result reparses with every edit visible at its address.
///
/// Structural count edits (`tags.count`, `stunt_jump.count`) resize their block
/// and rebuild the file first; every other edit resolves against the resized
/// save, so a single batch may grow an array and fill the new entries. An edit
/// that says a block has another length without making it so is refused.
///
/// A vehicle that changes in a garage takes its parts, its paint and its place along. They
/// are written before the edits, so that these have the last word.
pub fn apply_edits(
    save: &mut SaSaveFile,
    edits: &[(String, String)],
) -> Result<Vec<EditChange>, AppError>
{
    let mut changes = Vec::new();
    let mut regular = Vec::new();
    for (address, value) in edits
    {
        match structural_edit(save, address, value)?
        {
            Some(change) => changes.push(change),
            None => regular.push((address.clone(), value.clone())),
        }
    }
    for (field, value) in resolve_all(save, &with_their_vehicles(save, &regular)?)?
    {
        field.apply(&mut save.bytes, &value)?;
    }
    let fields = resolve_all(save, &regular)?;
    for (field, value) in &fields
    {
        let old = field.apply(&mut save.bytes, value)?;
        let new = field.read(&save.bytes).unwrap_or_default();
        changes.push(EditChange {
            address: field.address.clone(),
            old,
            new,
        });
    }
    refresh_checksum(&mut save.bytes)?;
    let reparsed = SaSaveFile::parse(save.bytes.clone()).map_err(|error| {
        AppError::Usage(format!("the save could not be read any more after the edit, so nothing was written: {error}"))
    })?;
    if !reparsed.checksum_ok()
    {
        return Err(AppError::Tool(
            "the edited save failed its checksum verification".to_string(),
        ));
    }
    refuse_other_lengths(save, &reparsed)?;
    for change in &changes
    {
        let field = resolve(&reparsed, &change.address)?;
        let read_back = field.read(&reparsed.bytes).unwrap_or_default();
        if read_back != change.new
        {
            return Err(AppError::Tool(format!(
                "edit {} did not survive the round trip: read back `{read_back}`",
                change.address
            )));
        }
    }
    save.blocks = reparsed.blocks;
    save.padding_start = reparsed.padding_start;
    save.notes = reparsed.notes;
    return Ok(changes);
}

/// The game reads the blocks one after another, each as long as its own counts
/// say, so a count that changes in place makes it lose its place in the save.
fn refuse_other_lengths(save: &SaSaveFile, edited: &SaSaveFile) -> Result<(), AppError>
{
    for (before, after) in save.blocks.iter().zip(&edited.blocks)
    {
        if before.length != after.length
        {
            return Err(AppError::Usage(format!(
                "the edit would say that block {} ({}) is {} byte(s) long, and it is {}: a number that says how much \
                 follows it cannot be changed alone, so nothing was written",
                before.number, before.name, after.length, before.length
            )));
        }
    }
    return Ok(());
}

fn backup_path(source: &Path, directory: &Path) -> PathBuf
{
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("save");
    let stamp = unix_now();
    let mut candidate = directory.join(format!("{stem}-{stamp}.b"));
    let mut counter = 1u32;
    while candidate.exists()
    {
        candidate = directory.join(format!("{stem}-{stamp}-{counter}.b"));
        counter = counter.saturating_add(1);
    }
    return candidate;
}

/// Write the edited save in place after saving and verifying a backup of the
/// original bytes.
fn write_in_place(
    source: &Path,
    backup_dir: &Path,
    original: &[u8],
    edited: &[u8],
    source_sha256: &str,
) -> Result<(PathBuf, String), AppError>
{
    fs::create_dir_all(backup_dir)
        .with_context(|| format!("create backup directory {}", backup_dir.display()))?;
    let backup = backup_path(source, backup_dir);
    write_bytes_atomic(&backup, original)
        .with_context(|| format!("write backup {}", backup.display()))?;
    let backup_sha = sha256_file(&backup)?;
    if backup_sha != source_sha256
    {
        return Err(AppError::Tool(format!(
            "the backup {} does not match the original save hash",
            backup.display()
        )));
    }
    write_bytes_atomic(source, edited)
        .with_context(|| format!("write edited save {}", source.display()))?;
    return Ok((backup, backup_sha));
}

/// Edit a save file. Without `output` the edit is written in place after a
/// backup under `backup_dir` (or `default_backup_dir`); with `output` a
/// derived file is written and the source is left untouched.
pub fn edit_save(
    source: &Path,
    output: Option<&Path>,
    backup_dir: Option<&Path>,
    default_backup_dir: &Path,
    edits: &[(String, String)],
) -> Result<EditReport, AppError>
{
    if edits.is_empty()
    {
        return Err(AppError::Usage("no edits were given".to_string()));
    }
    let original = fs::read(source)
        .with_context(|| format!("read save file {}", source.display()))?;
    let source_sha256 = sha256_file(source)?;
    let mut save = SaSaveFile::parse(original.clone())?;
    let changes = apply_edits(&mut save, edits)?;
    let edited = save.bytes.clone();
    let reparsed = SaSaveFile::parse(edited.clone())?;
    if !reparsed.checksum_ok()
    {
        return Err(AppError::Tool("the edited save checksum does not verify".to_string()));
    }
    let (destination, backup, backup_sha256) = match output
    {
        Some(output) =>
        {
            let source_now = sha256_file(source)?;
            if source_now != source_sha256
            {
                return Err(AppError::Tool(format!(
                    "source save {} changed while the derived save was prepared",
                    source.display()
                )));
            }
            write_bytes_atomic(output, &edited)
                .with_context(|| format!("write derived save {}", output.display()))?;
            (output.to_path_buf(), None, None)
        }
        None =>
        {
            let directory = backup_dir
                .map(Path::to_path_buf)
                .unwrap_or_else(|| default_backup_dir.to_path_buf());
            let (backup, backup_sha) =
                write_in_place(source, &directory, &original, &edited, &source_sha256)?;
            (source.to_path_buf(), Some(backup), Some(backup_sha))
        }
    };
    let written = SaSaveFile::parse(fs::read(&destination)?)?;
    if !written.checksum_ok()
    {
        return Err(AppError::Tool(format!(
            "{} did not verify after writing",
            destination.display()
        )));
    }
    return Ok(EditReport {
        source: source.display().to_string(),
        source_sha256,
        output: destination.display().to_string(),
        output_sha256: sha256_file(&destination)?,
        backup: backup.map(|path| path.display().to_string()),
        backup_sha256,
        checksum_ok: true,
        changes,
        notes: written.notes.clone(),
    });
}
