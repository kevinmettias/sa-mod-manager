//! What is kept of an edit that replaced a save file: a folder of its own with
//! the save as it was, under its name, and a record of the edit. By it an edit
//! can be taken back, and a history tells an edited save from the game's own. An
//! edit that was written to a file of its own leaves a record too.

use crate::platform::user_folders::are_the_persons_folders_in_use;
use crate::prelude::{
    AppError, Deserialize, Path, PathBuf, Serialize, fs, log_warn, sha256_file, unix_now, write_bytes_atomic,
};
use std::time::{SystemTime, UNIX_EPOCH};
use crate::reporting::{absolute_path, containing_directory};
use crate::workspace::content_identity::sha256_bytes;
use crate::workspace::save_sets::{file_mtime_nanos, set_file_mtime_nanos};
use super::{OpenedSave, SaveBackup};

const RECORD_FILE: &str = "edit.json";
const RECORD_VERSION: u32 = 1;

/// An edit of a save file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct EditRecord
{
    version: u32,
    /// The save as the edit left it.
    pub(crate) save: PathBuf,
    pub(crate) name_before: String,
    pub(crate) before_sha256: String,
    pub(crate) after_sha256: String,
    pub(crate) reason: String,
    pub(crate) edited_unix: u64,
    /// The part of the second, for edits that follow each other quickly.
    #[serde(default)]
    edited_nanos: u32,
    /// The save as it was, when it was kept somewhere else than with this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kept_at: Option<PathBuf>,
    /// The edit made a new file and left the save as it was.
    #[serde(default)]
    pub(crate) is_copy: bool,
}

/// An edit, and the file with the save as it was before. A new file has none,
/// and one that was kept can be deleted since.
#[derive(Clone, Debug)]
pub(crate) struct KeptEdit
{
    pub(crate) record: EditRecord,
    pub(crate) before: Option<PathBuf>,
}

impl EditRecord
{
    fn new(source: &Path, before_sha256: String, save: &Path, edited: &[u8], reason: &str) -> Self
    {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        return Self {
            version: RECORD_VERSION,
            save: absolute_path(save.to_path_buf()),
            name_before: source.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            before_sha256,
            after_sha256: sha256_bytes(edited),
            reason: reason.to_string(),
            edited_unix: now.as_secs(),
            edited_nanos: now.subsec_nanos(),
            kept_at: None,
            is_copy: false,
        };
    }

    fn write_to(&self, folder: &Path) -> Result<(), AppError>
    {
        let record = serde_json::to_vec_pretty(self).map_err(|err| return AppError::Tool(format!("record the edit: {err}")))?;
        return write_bytes_atomic(&folder.join(RECORD_FILE), &record);
    }
}

/// Keep `opened` and what `edited` makes of it at `destination`, before that is
/// written. The copy has the time of the save, and is read back. One that is
/// kept in a `directory` of the user's choice leaves a record at the usual place,
/// where an edit is looked for.
pub(super) fn keep(
    opened: &OpenedSave<'_>,
    destination: &Path,
    edited: &[u8],
    directory: Option<&Path>,
    reason: &str,
) -> Result<SaveBackup, AppError>
{
    let name = opened.path.file_name().unwrap_or_default();
    let usual = usual_directory(&containing_directory(opened.path));
    let folder = new_folder(directory.unwrap_or(&usual), opened.path)?;
    let copy = folder.join(name);
    write_bytes_atomic(&copy, opened.bytes)?;
    let sha256 = sha256_file(&copy)?;
    if sha256 != opened.sha256()
    {
        return Err(AppError::Tool(format!("the backup {} does not match the original save hash", copy.display())));
    }
    if let Some(saved_at) = file_mtime_nanos(opened.path)
        && let Err(error) = set_file_mtime_nanos(&copy, saved_at)
    {
        log_warn!("the backup {} has the time of the edit: {error}", copy.display());
    }
    let record = EditRecord::new(opened.path, sha256.clone(), destination, edited, reason);
    record.write_to(&folder)?;
    if directory.is_some_and(|directory| return resolved(directory) != resolved(&usual))
    {
        note(&EditRecord { kept_at: Some(absolute_path(copy.clone())), ..record }, &usual, opened.path);
    }
    return Ok(SaveBackup { place: copy.display().to_string(), sha256 });
}

/// Note that an edit of the save `source` was written to a new file, so that a
/// history does not take that for a save of the game.
pub(crate) fn note_copy(source: &Path, source_sha256: String, output: &Path, edited: &[u8], reason: &str)
{
    let record = EditRecord { is_copy: true, ..EditRecord::new(source, source_sha256, output, edited, reason) };
    note(&record, &usual_directory(&containing_directory(output)), output);
}

/// Leave a record in `directory`. The edit does not depend on it.
fn note(record: &EditRecord, directory: &Path, save: &Path)
{
    if let Err(error) = new_folder(directory, save).and_then(|folder| return record.write_to(&folder))
    {
        log_warn!("the edit of {} is not recorded: {error}", save.display());
    }
}

/// A new folder in `directory`, named for the save and the time.
fn new_folder(directory: &Path, save: &Path) -> Result<PathBuf, AppError>
{
    fs::create_dir_all(directory)
        .map_err(|err| return AppError::Usage(format!("create backup directory {}: {err}", directory.display())))?;
    let name = format!("{}-{}", save.file_stem().unwrap_or_default().to_string_lossy(), unix_now());
    let mut folder = directory.join(&name);
    let mut counter = 1u32;
    loop
    {
        match fs::create_dir(&folder)
        {
            Ok(()) => return Ok(folder),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists =>
            {
                folder = directory.join(format!("{name}-{counter}"));
                counter = counter.saturating_add(1);
            }
            Err(err) => return Err(AppError::Usage(format!("create backup directory {}: {err}", folder.display()))),
        }
    }
}

/// As [`usual_directory`], for the save at `path`.
pub(super) fn backup_folder_of(path: &Path) -> PathBuf
{
    return usual_directory(&containing_directory(path));
}

/// Where edits of the saves in `folder` are kept when nothing else is asked for.
pub(super) fn usual_directory(folder: &Path) -> PathBuf
{
    // Tests leave nothing in the player's own folder.
    if !are_the_persons_folders_in_use()
    {
        return folder.join("save-editor-backups");
    }
    let base = crate::settings::manager_config_directory().unwrap_or_else(std::env::temp_dir);
    return base.join("save-editor-backups");
}

/// The edits of the saves in `folder`, the oldest first.
pub(crate) fn edits_in(folder: &Path) -> Vec<KeptEdit>
{
    let Ok(folders) = fs::read_dir(usual_directory(folder)) else
    {
        return Vec::new();
    };
    let folder = resolved(&absolute_path(folder.to_path_buf()));
    let mut edits: Vec<KeptEdit> = folders
        .filter_map(|entry| {
            let kept = entry.ok()?.path();
            let record: EditRecord = serde_json::from_slice(&fs::read(kept.join(RECORD_FILE)).ok()?).ok()?;
            let is_from_there = resolved(&containing_directory(&record.save)).starts_with(&folder);
            let before = record.kept_at.clone().unwrap_or_else(|| return kept.join(&record.name_before));
            return is_from_there.then(|| return KeptEdit { before: Some(before).filter(|before| return before.is_file()), record });
        })
        .collect();
    edits.sort_by_cached_key(|KeptEdit { record, before }| return (record.edited_unix, record.edited_nanos, before.clone()));
    return edits;
}

/// The edits that replaced the save at `path`, the oldest first.
pub(crate) fn edits_of(path: &Path) -> Vec<KeptEdit>
{
    let path = absolute_path(path.to_path_buf());
    let folder = containing_directory(&path);
    let own = resolved(&folder);
    let mut edits = edits_in(&folder);
    edits.retain(|edit| {
        let names = edit.record.save.file_name().zip(path.file_name());
        return !edit.record.is_copy
            && names.is_some_and(|(edited, name)| return edited.eq_ignore_ascii_case(name))
            && resolved(&containing_directory(&edit.record.save)) == own;
    });
    return edits;
}

/// One folder can be spelled two ways, such as through a junction.
fn resolved(folder: &Path) -> PathBuf
{
    return fs::canonicalize(folder).unwrap_or_else(|_| return folder.to_path_buf());
}
