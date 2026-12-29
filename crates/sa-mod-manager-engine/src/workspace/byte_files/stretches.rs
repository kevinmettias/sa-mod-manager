//! Writing only what changed into a file that is too large to be written whole. The bytes that were
//! there are kept in a record first, by which the edit can be taken back.

use crate::prelude::{AppError, Deserialize, Path, PathBuf, Serialize, fs, unix_now, write_bytes_atomic};
use crate::reporting::absolute_path;
use sa_mod_manager_byte_editing::document::Document;
use sa_mod_manager_byte_editing::source::{ByteSource, FileBytes};
use sa_mod_manager_byte_editing::values::hex;
use std::io::{Seek, SeekFrom, Write};
use super::cannot;

const RECORD_ENDING: &str = "stretches.json";
/// More than this is no edit by hand any more, and its record would be as large as the file.
const MOST_CHANGED: u64 = 64 * 1024 * 1024;

/// An edit that was written into a file in place.
#[derive(Debug, Serialize, Deserialize)]
struct Record
{
    file: PathBuf,
    length: u64,
    edited_unix: u64,
    #[serde(default)]
    is_taken_back: bool,
    stretches: Vec<Stretch>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Stretch
{
    at: u64,
    before: String,
    after: String,
}

fn bytes_of(text: &str) -> Result<Vec<u8>, AppError>
{
    let bytes = text.split_whitespace().map(|digits| return u8::from_str_radix(digits, 16));
    return bytes.collect::<Result<Vec<u8>, _>>().map_err(|err| return AppError::Usage(format!("the record of the edit is damaged: {err}")));
}

/// Write the changed stretches of `document` into the file at `path`. Returns the record.
pub(super) fn write<Source: ByteSource>(path: &Path, document: &Document<Source>, folder: &Path) -> Result<PathBuf, AppError>
{
    if fs::metadata(path)?.permissions().readonly()
    {
        return Err(AppError::Usage(format!("{} is marked read-only, so it was left as it is", path.display())));
    }
    let changed = document.changed_stretches();
    if changed.iter().map(|stretch| return stretch.length).sum::<u64>() > MOST_CHANGED
    {
        return Err(AppError::Usage("too much is changed to write it in place; write the changes to a new file".to_string()));
    }
    let mut stretches = Vec::new();
    for stretch in changed
    {
        let length = usize::try_from(stretch.length).unwrap_or(usize::MAX);
        let before = document.original().bytes(stretch.at, length);
        let after = document.bytes(stretch.at, length);
        let (Some(before), Some(after)) = (before, after) else
        {
            return Err(cannot("read", path, &format!("the bytes at {:#x}", stretch.at)));
        };
        stretches.push(Stretch { at: stretch.at, before: hex(&before), after: hex(&after) });
    }
    let record = Record {
        file: absolute_path(path.to_path_buf()),
        length: document.length(),
        edited_unix: unix_now(),
        is_taken_back: false,
        stretches,
    };
    let kept = new_record_path(folder, path)?;
    write_record(&kept, &record)?;
    if let Err(failure) = put(path, &record, |stretch| return &stretch.after)
    {
        let restored = put(path, &record, |stretch| return &stretch.before);
        let now = if restored.is_ok() { "the bytes from before the edit are back" } else { "the bytes from before could not be put back either" };
        return Err(AppError::Tool(format!("{failure}; {now}; they are kept in {}", kept.display())));
    }
    return Ok(kept);
}

fn write_record(kept: &Path, record: &Record) -> Result<(), AppError>
{
    let text = serde_json::to_vec_pretty(record).map_err(|err| return AppError::Tool(format!("record the edit: {err}")))?;
    return write_bytes_atomic(kept, &text);
}

fn new_record_path(folder: &Path, path: &Path) -> Result<PathBuf, AppError>
{
    fs::create_dir_all(folder).map_err(|err| return cannot("create", folder, &err))?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let now = unix_now();
    let mut candidates = (0u32..).map(|counter| return folder.join(format!("{name}-{now}-{counter}.{RECORD_ENDING}")));
    return candidates.find(|candidate| return !candidate.exists()).ok_or_else(|| return cannot("create a record in", folder, &"it is full"));
}

/// Write one side of every stretch, and read it back.
fn put(path: &Path, record: &Record, side: fn(&Stretch) -> &String) -> Result<(), AppError>
{
    let mut file = fs::OpenOptions::new().write(true).open(path).map_err(|err| return cannot("write", path, &err))?;
    for stretch in &record.stretches
    {
        file.seek(SeekFrom::Start(stretch.at)).map_err(|err| return cannot("write", path, &err))?;
        file.write_all(&bytes_of(side(stretch))?).map_err(|err| return cannot("write", path, &err))?;
    }
    file.sync_all().map_err(|err| return cannot("write", path, &err))?;
    drop(file);
    return if holds(path, record, side)? { Ok(()) } else { Err(cannot("write", path, &"it does not hold what was written")) };
}

fn holds(path: &Path, record: &Record, side: fn(&Stretch) -> &String) -> Result<bool, AppError>
{
    let file = FileBytes::open(path).map_err(|err| return cannot("read", path, &err))?;
    for stretch in &record.stretches
    {
        let bytes = bytes_of(side(stretch))?;
        if file.bytes(stretch.at, bytes.len()).as_ref() != Some(&bytes)
        {
            return Ok(false);
        }
    }
    return Ok(file.end() == record.length);
}

fn read_record(kept: &Path) -> Option<Record>
{
    return serde_json::from_slice(&fs::read(kept).ok()?).ok();
}

/// The record of the last such edit of the file at `path` that was not taken back.
pub(super) fn last_of(path: &Path, folder: &Path) -> Option<PathBuf>
{
    let path = absolute_path(path.to_path_buf());
    let records = fs::read_dir(folder).ok()?.filter_map(|entry| {
        let kept = entry.ok()?.path();
        let is_record = kept.to_string_lossy().ends_with(RECORD_ENDING);
        let record = is_record.then(|| return read_record(&kept)).flatten()?;
        return (record.file == path && !record.is_taken_back).then_some((record.edited_unix, kept));
    });
    return records.max().map(|(_, kept)| return kept);
}

/// Put the bytes from before the edit back, if the file still holds what the edit left.
pub(super) fn take_back(kept: &Path) -> Result<(), AppError>
{
    let record = read_record(kept).ok_or_else(|| return cannot("read", kept, &"the record of the edit is damaged"))?;
    if !holds(&record.file, &record, |stretch| return &stretch.after)?
    {
        return Err(AppError::Usage(format!(
            "{} was changed since its last edit; the bytes from before the edit are in {}",
            record.file.display(),
            kept.display()
        )));
    }
    put(&record.file, &record, |stretch| return &stretch.before)?;
    return write_record(kept, &Record { is_taken_back: true, ..record });
}
