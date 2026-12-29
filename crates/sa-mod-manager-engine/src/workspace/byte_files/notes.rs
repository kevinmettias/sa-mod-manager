//! What a person found out about the places of a file: a name, how the bytes there are read, and some
//! words. The notes are kept with the data of the manager, and the file itself knows nothing of them.

use crate::prelude::{AppError, Deserialize, Path, PathBuf, Serialize, fs, write_bytes_atomic};
use crate::settings::manager_config_directory;
use crate::workspace::content_identity::sha256_bytes;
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

#[derive(Serialize, Deserialize)]
struct KeptNotes
{
    /// Which file they are about, for a person who looks into the folder.
    file: String,
    notes: Vec<ByteNote>,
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
    let folder = manager_config_directory().ok_or_else(|| return AppError::Tool("the manager has no folder for its data".to_string()))?;
    return Ok(folder.join("byte-notes").join(format!("{}.json", digest.get(..16).unwrap_or(digest))));
}

/// The notes about a file, by their place.
pub fn notes_of(path: &Path) -> Result<Vec<ByteNote>, AppError>
{
    let kept = place_of_notes(path)?;
    if !kept.is_file()
    {
        return Ok(Vec::new());
    }
    let text = fs::read(&kept).map_err(|err| return cannot("read", &kept, &err))?;
    let kept: KeptNotes = serde_json::from_slice(&text).map_err(|err| return cannot("read", &kept, &err))?;
    return Ok(kept.notes);
}

fn keep(path: &Path, mut notes: Vec<ByteNote>) -> Result<Vec<ByteNote>, AppError>
{
    notes.sort_by_key(|note| return (note.at, note.length));
    let kept = KeptNotes { file: path.display().to_string(), notes };
    let text = serde_json::to_vec_pretty(&kept).map_err(|err| return AppError::Tool(format!("write the notes: {err}")))?;
    write_bytes_atomic(&place_of_notes(path)?, &text)?;
    return Ok(kept.notes);
}

/// Keep a note, in place of the one with its name. Returns all of them.
pub fn put_note(path: &Path, note: ByteNote) -> Result<Vec<ByteNote>, AppError>
{
    let mut notes = notes_of(path)?;
    notes.retain(|known| return known.name != note.name);
    notes.push(note);
    return keep(path, notes);
}

/// Take a note away. Returns the ones that are left.
pub fn remove_note(path: &Path, name: &str) -> Result<Vec<ByteNote>, AppError>
{
    let mut notes = notes_of(path)?;
    let before = notes.len();
    notes.retain(|known| return known.name != name);
    if notes.len() == before
    {
        return Err(AppError::Usage(format!("{} has no note `{name}`", path.display())));
    }
    return keep(path, notes);
}
