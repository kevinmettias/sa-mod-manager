//! What a person found out about the places of a file: a name, how the bytes there are read, and some
//! words. The notes are kept with the data of the manager, and the file itself knows nothing of them.

use crate::prelude::{AppError, Deserialize, Path, PathBuf, Serialize, fs, write_bytes_atomic};
use crate::platform::user_folders::are_the_persons_folders_in_use;
use crate::settings::manager_config_directory;
use crate::workspace::content_identity::sha256_bytes;
use sa_mod_manager_byte_editing::records::{Column, KnownList, Records};
use sa_mod_manager_byte_editing::source::ByteSource;
use sa_mod_manager_byte_editing::values::ValueKind;
use std::ops::Range;
use super::cannot;

/// So much of a text or a row of bytes is shown.
const SHOWN_BYTES: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByteNote
{
    /// Each name is there once.
    pub name: String,
    pub at: u64,
    pub length: u64,
    /// How the bytes are read, as [`ValueKind::parse`] names it.
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
}

/// A column of a list that a person described. Without a name only its kind is known.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotedColumn
{
    pub offset: usize,
    pub length: usize,
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
}

/// A list of equal records that a person described: where it is, and what stands in its columns.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotedList
{
    /// Each name is there once.
    pub name: String,
    pub at: u64,
    /// How many bytes a record has.
    pub length: usize,
    pub count: u64,
    pub columns: Vec<NotedColumn>,
}

impl NotedList
{
    /// What is known about a list, under a name.
    pub fn of(name: &str, list: &Records) -> Result<Self, AppError>
    {
        let name = name.trim();
        if name.is_empty() || name.contains(['[', ']'])
        {
            return Err(AppError::Usage("a list needs a name without brackets".to_string()));
        }
        let columns = list.columns.iter().map(|column| {
            return NotedColumn { offset: column.offset, length: column.length, kind: column.kind.id(), name: list.name(column).unwrap_or_default().to_string() };
        });
        return Ok(Self { name: name.to_string(), at: list.from, length: list.length, count: list.count, columns: columns.collect() });
    }

    /// The list, to be shown as a table.
    #[must_use]
    pub fn known(&self) -> KnownList
    {
        let columns = self.columns.iter().filter_map(|column| {
            let kind = ValueKind::parse(&column.kind).ok()?;
            return Some((Column { offset: column.offset, length: column.length, kind, is_same: false }, column.name.clone()));
        });
        return KnownList::new(&self.name, self.at, self.length, self.count, columns.collect());
    }
}

#[derive(Default, Serialize, Deserialize)]
struct KeptNotes
{
    /// Which file they are about, for a person who looks into the folder.
    file: String,
    notes: Vec<ByteNote>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lists: Vec<NotedList>,
}

impl ByteNote
{
    /// A note is as long as its kind; only a text or a row of bytes needs to be told how long it is.
    pub fn new(name: &str, at: u64, kind: &str, length: Option<u64>) -> Result<Self, AppError>
    {
        let name = name.trim();
        if name.is_empty()
        {
            return Err(AppError::Usage("a note needs a name".to_string()));
        }
        let kind = ValueKind::parse(kind).map_err(AppError::Usage)?;
        let own = kind.length().and_then(|length| return u64::try_from(length).ok());
        let length = own.or(length).filter(|length| return *length > 0);
        let length = length.ok_or_else(|| return AppError::Usage(format!("say how many bytes `{name}` has")))?;
        return Ok(Self { name: name.to_string(), at, length, kind: kind.id(), words: String::new() });
    }

    #[must_use]
    pub fn place(&self) -> Range<u64>
    {
        return self.at..self.at.saturating_add(self.length);
    }

    /// What stands there now.
    #[must_use]
    pub fn value(&self, source: &dyn ByteSource) -> Option<String>
    {
        let kind = ValueKind::parse(&self.kind).ok()?;
        let whole = usize::try_from(self.length).ok()?;
        let shown = kind.show(&source.bytes(self.at, whole.min(SHOWN_BYTES))?)?;
        return Some(if whole > SHOWN_BYTES { format!("{shown} \u{2026}") } else { shown });
    }
}

fn place_of_notes(path: &Path) -> Result<PathBuf, AppError>
{
    let whole = path.canonicalize().map_err(|err| return cannot("find", path, &err))?;
    let digest = sha256_bytes(whole.to_string_lossy().to_lowercase().as_bytes());
    let digest = digest.rsplit(':').next().unwrap_or_default();
    // Tests leave nothing in the person's own folder.
    let folder = if are_the_persons_folders_in_use() { manager_config_directory() } else { whole.parent().map(Path::to_path_buf) };
    let folder = folder.ok_or_else(|| return AppError::Tool("the manager has no folder for its data".to_string()))?;
    return Ok(folder.join("byte-notes").join(format!("{}.json", digest.get(..16).unwrap_or(digest))));
}

fn kept_about(path: &Path) -> Result<KeptNotes, AppError>
{
    let kept = place_of_notes(path)?;
    if !kept.is_file()
    {
        return Ok(KeptNotes::default());
    }
    let text = fs::read(&kept).map_err(|err| return cannot("read", &kept, &err))?;
    return serde_json::from_slice(&text).map_err(|err| return cannot("read", &kept, &err));
}

fn keep(path: &Path, mut kept: KeptNotes) -> Result<KeptNotes, AppError>
{
    kept.file = path.display().to_string();
    kept.notes.sort_by_key(|note| return (note.at, note.length));
    kept.lists.sort_by_key(|list| return list.at);
    let text = serde_json::to_vec_pretty(&kept).map_err(|err| return AppError::Tool(format!("write the notes: {err}")))?;
    write_bytes_atomic(&place_of_notes(path)?, &text)?;
    return Ok(kept);
}

/// The notes about a file, by their place.
pub fn notes_of(path: &Path) -> Result<Vec<ByteNote>, AppError>
{
    return Ok(kept_about(path)?.notes);
}

/// The lists that were described in a file, by their place.
pub fn noted_lists(path: &Path) -> Result<Vec<NotedList>, AppError>
{
    return Ok(kept_about(path)?.lists);
}

/// Keep a note, in place of the one with its name. Returns all of them.
pub fn put_note(path: &Path, note: ByteNote) -> Result<Vec<ByteNote>, AppError>
{
    let mut kept = kept_about(path)?;
    kept.notes.retain(|known| return known.name != note.name);
    kept.notes.push(note);
    return Ok(keep(path, kept)?.notes);
}

/// Keep what is known about a list, in place of the one with its name. Returns all of them.
pub fn put_list(path: &Path, list: NotedList) -> Result<Vec<NotedList>, AppError>
{
    let mut kept = kept_about(path)?;
    kept.lists.retain(|known| return known.name != list.name);
    kept.lists.push(list);
    return Ok(keep(path, kept)?.lists);
}

/// Take a note away, or a list. Returns what is left.
pub fn remove_note(path: &Path, name: &str) -> Result<(Vec<ByteNote>, Vec<NotedList>), AppError>
{
    let mut kept = kept_about(path)?;
    let before = (kept.notes.len(), kept.lists.len());
    kept.notes.retain(|known| return known.name != name);
    kept.lists.retain(|known| return known.name != name);
    if (kept.notes.len(), kept.lists.len()) == before
    {
        return Err(AppError::Usage(format!("{} has no note `{name}`", path.display())));
    }
    let kept = keep(path, kept)?;
    return Ok((kept.notes, kept.lists));
}
