//! The `archive_format` operation: what an archive holds and how to write it
//! with entries replaced or without one, whatever its format.
//!
//! The host names no format. It asks the module whose package claims the
//! archive's extension, and that module hands [`answer`] the formats its game
//! uses; the archive's first bytes choose among them.
//!
//! - `verify` `{root, path}` answers `{valid, problems, entries}`, each entry
//!   with the name, offset and length of its stored bytes, and `packed` when
//!   they are compressed or encrypted.
//! - `plan_replace` `{root, path, edits}`, each edit
//!   `{entry, payload_bytes, payload_head_hex}`, answers
//!   `{prefix_hex, segments, edits}`: the new archive is the prefix, then
//!   each segment copied from the archive (`source`) or from the new file of
//!   the edit whose place in the request it names (`payload`, `edit`), or
//!   zeroes. `edits` says for each edit, in the same order, `{entry,
//!   replaced}`: the entry as the archive spells it, and whether it was there.
//! - `plan_remove` `{root, path, entry}` answers `{prefix_hex, segments}`, the
//!   archive without that entry.
//!
//! An archive that cannot be written correctly, and two edits of one entry,
//! answer `{error}`.

use crate::request::{decode_hex, encode_hex, text};
use sa_mod_manager_archive_plan::{ArchiveListing, EditPlan, EditSegment, EntryEdit, RangeReader};
use sa_mod_manager_file_system::sandbox_fs;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// How many of an archive's first bytes tell the formats apart.
const HEAD_BYTES: u64 = 4;

/// An archive the host let the module read.
pub struct OpenArchive
{
    pub path: PathBuf,
    pub reader: RangeReader<sandbox_fs::File>,
}

/// One archive format a game uses.
pub struct ArchiveFormat
{
    /// Whether an archive that starts with these bytes is of this format.
    pub recognises: fn(&[u8]) -> bool,
    pub list: fn(&mut OpenArchive) -> Result<ArchiveListing, String>,
    pub plan: fn(&mut OpenArchive, &[EntryEdit<'_>]) -> Result<EditPlan, String>,
    /// The archive without the entry of this name, for a format an entry can be
    /// taken out of.
    pub remove: Option<fn(&mut OpenArchive, &str) -> Result<EditPlan, String>>,
}

/// Answer the request with the format the archive is of.
#[must_use]
pub fn answer(request: &Value, formats: &[ArchiveFormat]) -> Value
{
    sandbox_fs::configure_root(Path::new(&text(request, "root").replace('\\', "/")));
    let path = PathBuf::from(text(request, "path").replace('\\', "/"));
    let answer = open(path, formats).and_then(|(format, mut archive)| {
        return match text(request, "action")
        {
            "verify" => (format.list)(&mut archive).map(|listing| return listing_json(&listing)),
            "plan_replace" => plan(format, &mut archive, request).map(|plan| return plan_json(&plan)),
            "plan_remove" => match format.remove
            {
                Some(remove) => remove(&mut archive, text(request, "entry")).map(|plan| return plan_json(&plan)),
                None => Err("this package does not take entries out of archives of this format".to_string()),
            },
            other => Err(format!("unknown archive_format action `{other}`")),
        };
    });
    return answer.unwrap_or_else(|reason| return json!({ "error": reason }));
}

fn open(path: PathBuf, formats: &[ArchiveFormat]) -> Result<(&ArchiveFormat, OpenArchive), String>
{
    let describe = |error: std::io::Error| return format!("read {}: {error}", path.display());
    let file = sandbox_fs::File::open(&path).map_err(describe)?;
    let length = file.metadata().map_err(describe)?.len();
    let mut reader = RangeReader::new(file, length);
    let head = reader.read(0, HEAD_BYTES)?;
    let format = formats.iter().find(|format| return (format.recognises)(&head)).ok_or_else(|| {
        return format!("no archive format this package reads starts with the bytes {}", encode_hex(&head));
    })?;
    return Ok((format, OpenArchive { path, reader }));
}

/// One edit as the request holds it. The head is decoded here, where the edits
/// the format crates read can borrow it.
struct AskedEdit<'a>
{
    entry: &'a str,
    length: u64,
    head: Vec<u8>,
}

impl<'a> AskedEdit<'a>
{
    fn read(edit: &'a Value) -> Result<Self, String>
    {
        let length = edit
            .get("payload_bytes")
            .and_then(Value::as_u64)
            .ok_or_else(|| return "an edit has no `payload_bytes`".to_string())?;
        let head = decode_hex(text(edit, "payload_head_hex"))
            .ok_or_else(|| return "an edit's `payload_head_hex` is not hexadecimal".to_string())?;
        return Ok(Self { entry: text(edit, "entry"), length, head });
    }
}

fn plan(format: &ArchiveFormat, archive: &mut OpenArchive, request: &Value) -> Result<EditPlan, String>
{
    let asked: Vec<AskedEdit<'_>> = request
        .get("edits")
        .and_then(Value::as_array)
        .ok_or_else(|| return "the request has no `edits`".to_string())?
        .iter()
        .map(AskedEdit::read)
        .collect::<Result<_, _>>()?;
    let edits: Vec<EntryEdit<'_>> = asked
        .iter()
        .map(|edit| return EntryEdit { entry: edit.entry, length: edit.length, head: &edit.head })
        .collect();
    return (format.plan)(archive, &edits);
}

fn listing_json(listing: &ArchiveListing) -> Value
{
    let entries: Vec<Value> = listing
        .entries
        .iter()
        .map(|entry| {
            return json!({
                "name": entry.name,
                "offset": entry.offset,
                "length": entry.length,
                "packed": entry.packed,
            });
        })
        .collect();
    return json!({
        "valid": listing.problems.is_empty(),
        "problems": listing.problems,
        "entries": entries,
    });
}

fn plan_json(plan: &EditPlan) -> Value
{
    let segments: Vec<Value> = plan
        .segments
        .iter()
        .map(|segment| {
            return match *segment
            {
                EditSegment::Source { offset, length } => json!({ "kind": "source", "offset": offset, "length": length }),
                EditSegment::Payload { edit, offset, length } =>
                {
                    json!({ "kind": "payload", "edit": edit, "offset": offset, "length": length })
                }
                EditSegment::Zero { length } => json!({ "kind": "zero", "length": length }),
            };
        })
        .collect();
    let entries: Vec<Value> = plan
        .entries
        .iter()
        .map(|entry| return json!({ "entry": entry.name, "replaced": entry.replaced }))
        .collect();
    return json!({
        "prefix_hex": encode_hex(&plan.prefix),
        "segments": segments,
        "edits": entries,
    });
}

#[cfg(test)]
mod tests;
