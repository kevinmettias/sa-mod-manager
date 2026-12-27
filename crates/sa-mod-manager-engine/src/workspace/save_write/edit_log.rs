//! What is kept of an edit that replaced a save file: a folder of its own with
//! the save as it was, under its name, and a record of the edit. By it an edit
//! can be taken back, and a history tells an edited save from the game's own.

use crate::platform::user_folders::are_the_persons_folders_in_use;
use crate::prelude::{
    AppError, Deserialize, Path, PathBuf, Serialize, fs, log_warn, sha256_file, unix_now, write_bytes_atomic,
};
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
}

/// An edit, and the file with the save as it was before.
#[derive(Clone, Debug)]
pub(crate) struct KeptEdit
{
    pub(crate) record: EditRecord,
    pub(crate) before: PathBuf,
}

/// Keep `opened` and what `edited` makes of it at `destination`, before that is
/// written. The copy has the time of the save, and is read back.
pub(super) fn keep(
    opened: &OpenedSave<'_>,
    destination: &Path,
    edited: &[u8],
    directory: &Path,
    reason: &str,
) -> Result<SaveBackup, AppError>
{
    let name = opened.path.file_name().unwrap_or_default();
    let folder = new_folder(directory, opened.path)?;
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
    let record = EditRecord {
        version: RECORD_VERSION,
        save: absolute_path(destination.to_path_buf()),
        name_before: name.to_string_lossy().into_owned(),
        before_sha256: sha256.clone(),
        after_sha256: sha256_bytes(edited),
        reason: reason.to_string(),
        edited_unix: unix_now(),
    };
    let record = serde_json::to_vec_pretty(&record).map_err(|err| return AppError::Tool(format!("record the edit: {err}")))?;
    write_bytes_atomic(&folder.join(RECORD_FILE), &record)?;
    return Ok(SaveBackup { place: copy.display().to_string(), sha256 });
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
            let before = kept.join(&record.name_before);
            let is_from_there = resolved(&containing_directory(&record.save)).starts_with(&folder);
            return (is_from_there && before.is_file()).then_some(KeptEdit { record, before });
        })
        .collect();
    edits.sort_by(|left, right| {
        return left.record.edited_unix.cmp(&right.record.edited_unix).then_with(|| return left.before.cmp(&right.before));
    });
    return edits;
}

/// The edits of the save at `path`, the oldest first.
pub(crate) fn edits_of(path: &Path) -> Vec<KeptEdit>
{
    let path = absolute_path(path.to_path_buf());
    let folder = containing_directory(&path);
    let own = resolved(&folder);
    let mut edits = edits_in(&folder);
    edits.retain(|edit| {
        let names = edit.record.save.file_name().zip(path.file_name());
        return names.is_some_and(|(edited, name)| return edited.eq_ignore_ascii_case(name))
            && resolved(&containing_directory(&edit.record.save)) == own;
    });
    return edits;
}

/// One folder can be spelled two ways, such as through a junction.
fn resolved(folder: &Path) -> PathBuf
{
    return fs::canonicalize(folder).unwrap_or_else(|_| return folder.to_path_buf());
}
