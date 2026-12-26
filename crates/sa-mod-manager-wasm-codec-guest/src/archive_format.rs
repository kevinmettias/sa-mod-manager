//! The `archive_format` operation: what an archive holds and how to write it
//! with entries replaced, whatever its format.
//!
//! The host names no format. It asks the plugin whose package claims the
//! archive's extension, and the archive's first bytes choose the reader here.
//!
//! - `verify` `{root, path}` answers `{valid, problems, entries}`, each entry
//!   with the name, offset and length of its stored bytes.
//! - `plan_replace` `{root, path, edits}`, each edit
//!   `{entry, payload_bytes, payload_head_hex}`, answers
//!   `{prefix_hex, segments, edits}`: the new archive is the prefix, then
//!   each segment copied from the archive (`source`) or from the new file of
//!   the edit whose place in the request it names (`payload`, `edit`), or
//!   zeroes. `edits` says for each edit, in the same order, `{entry,
//!   replaced}`: the entry as the archive spells it, and whether it was there.
//!
//! An archive that cannot be written correctly, and two edits of one entry,
//! answer `{error}`.

use std::path::{Path, PathBuf};

use sa_mod_manager_archive_plan::{
    ArchiveEntry, ArchiveListing, EditPlan, EditSegment, EditedEntry, EntryEdit, RangeReader,
};
use sa_mod_manager_file_system::sandbox_fs;
use sa_mod_manager_gta_sa_img::edit_plan as sector_archive;
use serde_json::{Value, json};

use super::{decode_hex, encode_hex};

/// The first bytes of a San Andreas and Vice City style `VER2` archive.
const SECTOR_ARCHIVE_MAGIC: &[u8] = b"VER2";
const SECTOR_BYTES: u64 = 2048;
const HEAD_BYTES: u64 = 4;

/// The archive formats this module reads, told apart by their first bytes.
#[derive(Clone, Copy)]
enum Format
{
    SectorArchive,
    Packfile,
    RagePackage,
}

impl Format
{
    fn from_head(head: &[u8]) -> Result<Self, String>
    {
        if head.starts_with(SECTOR_ARCHIVE_MAGIC)
        {
            return Ok(Self::SectorArchive);
        }
        if sa_mod_manager_volition_codecs::packfile_rewrite::is_packfile(head)
        {
            return Ok(Self::Packfile);
        }
        if sa_mod_manager_rage_package::is_rage_package(head)
        {
            return Ok(Self::RagePackage);
        }
        return Err(format!(
            "no archive format this package reads starts with the bytes {}",
            encode_hex(head)
        ));
    }
}

pub(super) fn handle(request: &Value) -> Value
{
    let root = text(request, "root").replace('\\', "/");
    sandbox_fs::configure_root(Path::new(&root));
    let path = PathBuf::from(text(request, "path").replace('\\', "/"));
    let answer = match text(request, "action")
    {
        "verify" => list(&path).map(listing_json),
        "plan_replace" => plan(&path, request).map(|plan| return plan_json(&plan)),
        other => Err(format!("unknown archive_format action `{other}`")),
    };
    return answer.unwrap_or_else(|reason| return json!({ "error": reason }));
}

fn text<'a>(request: &'a Value, key: &str) -> &'a str
{
    return request.get(key).and_then(Value::as_str).unwrap_or_default();
}

fn open(path: &Path) -> Result<(Format, RangeReader<sandbox_fs::File>), String>
{
    let describe = |error: std::io::Error| return format!("read {}: {error}", path.display());
    let file = sandbox_fs::File::open(path).map_err(describe)?;
    let length = file.metadata().map_err(describe)?.len();
    let mut reader = RangeReader::new(file, length);
    let format = Format::from_head(&reader.read(0, HEAD_BYTES)?)?;
    return Ok((format, reader));
}

fn list(path: &Path) -> Result<ArchiveListing, String>
{
    let (format, mut reader) = open(path)?;
    return match format
    {
        Format::SectorArchive => list_sector_archive(path),
        Format::Packfile => sa_mod_manager_volition_codecs::packfile_rewrite::list_packfile(&mut reader),
        Format::RagePackage => sa_mod_manager_rage_package::list_rage_package(&mut reader),
    };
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

fn plan(path: &Path, request: &Value) -> Result<EditPlan, String>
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
    let (format, mut reader) = open(path)?;
    return match format
    {
        Format::SectorArchive => plan_sector_archive(path, &edits),
        Format::Packfile =>
        {
            sa_mod_manager_volition_codecs::packfile_rewrite::plan_packfile_edits(&mut reader, &edits)
        }
        Format::RagePackage => sa_mod_manager_rage_package::plan_rage_package_edits(&mut reader, &edits),
    };
}

fn list_sector_archive(path: &Path) -> Result<ArchiveListing, String>
{
    let info = sa_mod_manager_gta_sa_img::inspect_img_archive(path, usize::MAX, None)
        .map_err(|error| return error.to_string())?;
    let verification = sa_mod_manager_gta_sa_img::verify_img_archive(path)
        .map_err(|error| return error.to_string())?;
    let entries = info
        .sample
        .into_iter()
        .map(|entry| {
            return ArchiveEntry {
                offset: u64::from(entry.offset_sectors).saturating_mul(SECTOR_BYTES),
                length: entry.bytes,
                name: entry.name,
            };
        })
        .collect();
    let problems = verification
        .out_of_bounds
        .into_iter()
        .map(|entry| return format!("an entry lies outside the archive: {entry}"))
        .chain(verification.empty_names.iter().map(|index| return format!("entry {index} has no name")))
        .chain(verification.duplicate_names.iter().map(|names| return format!("entries share one name: {names}")))
        .chain(verification.overlaps)
        .collect();
    return Ok(ArchiveListing { entries, problems });
}

fn plan_sector_archive(path: &Path, edits: &[EntryEdit<'_>]) -> Result<EditPlan, String>
{
    sa_mod_manager_archive_plan::check_edits(edits)?;
    let files: Vec<sector_archive::EntryFile<'_>> = edits
        .iter()
        .map(|edit| return sector_archive::EntryFile { entry: edit.entry, bytes: edit.length })
        .collect();
    let planned = sector_archive::plan_edits(path, &files).map_err(|error| return error.to_string())?;
    let mut plan = EditPlan {
        prefix: planned.prefix,
        segments: Vec::with_capacity(planned.segments.len()),
        entries: planned
            .edited
            .into_iter()
            .map(|entry| return EditedEntry { name: entry.name, replaced: entry.replaced })
            .collect(),
    };
    for segment in planned.segments
    {
        plan.push(match segment
        {
            sector_archive::EditSegment::Source { offset, length } => EditSegment::Source { offset, length },
            sector_archive::EditSegment::File { file, length } => EditSegment::Payload { edit: file, offset: 0, length },
            sector_archive::EditSegment::Zero { length } => EditSegment::Zero { length },
        });
    }
    return Ok(plan);
}

fn listing_json(listing: ArchiveListing) -> Value
{
    let entries: Vec<Value> = listing
        .entries
        .iter()
        .map(|entry| {
            return json!({ "name": entry.name, "offset": entry.offset, "length": entry.length });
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
mod tests
{
    use super::*;

    /// A `VER2` archive with two one-sector entries.
    fn sector_archive() -> Vec<u8>
    {
        let mut bytes = b"VER2".to_vec();
        bytes.extend(2u32.to_le_bytes());
        for (sector, name) in [(1u32, "one.dff"), (2, "two.txd")]
        {
            bytes.extend(sector.to_le_bytes());
            bytes.extend(1u32.to_le_bytes());
            let mut field = name.as_bytes().to_vec();
            field.resize(24, 0);
            bytes.extend(field);
        }
        for fill in [0x11u8, 0x22]
        {
            bytes.resize(bytes.len().next_multiple_of(2048), 0);
            bytes.extend(vec![fill; 2048]);
        }
        return bytes;
    }

    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn ask(path: &Path, request: &Value) -> Value
    {
        let mut request = request.clone();
        let folder = path.parent().expect("the fixture lies in a folder");
        request["operation"] = json!("archive_format");
        request["root"] = json!(folder.to_string_lossy());
        request["path"] = json!(path.to_string_lossy());
        return crate::handle(&request);
    }

    #[test]
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn a_sector_archive_is_listed_and_planned_through_the_neutral_protocol()
    {
        let folder = std::env::temp_dir().join(format!("sa-mod-manager-guest-archive-format-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("create the fixture folder");
        let path = folder.join("models.img");
        let bytes = sector_archive();
        std::fs::write(&path, &bytes).expect("write the archive");

        let listing = ask(&path, &json!({ "action": "verify" }));
        assert_eq!(listing["valid"], json!(true), "{listing}");
        assert_eq!(listing["entries"][1], json!({ "name": "two.txd", "offset": 4096, "length": 2048 }));

        let plan = ask(&path, &json!({
            "action": "plan_replace", "edits": [
                { "entry": "new.col", "payload_bytes": 2048, "payload_head_hex": "" },
                { "entry": "ONE.dff", "payload_bytes": 3000, "payload_head_hex": "00ff" },
            ],
        }));
        assert_eq!(plan["edits"], json!([
            { "entry": "new.col", "replaced": false },
            { "entry": "one.dff", "replaced": true },
        ]), "{plan}");
        assert_eq!(plan["segments"], json!([
            { "kind": "payload", "edit": 1, "offset": 0, "length": 3000 },
            { "kind": "zero", "length": 1096 },
            { "kind": "source", "offset": 4096, "length": 2048 },
            { "kind": "payload", "edit": 0, "offset": 0, "length": 2048 },
        ]));
        for (edits, reason) in [
            (json!([]), "no entry"),
            (json!([{ "entry": "one.dff" }]), "payload_bytes"),
            (json!([{ "entry": "a", "payload_bytes": 1 }, { "entry": "A", "payload_bytes": 1 }]), "twice"),
        ]
        {
            let refused = ask(&path, &json!({ "action": "plan_replace", "edits": edits }));
            assert!(refused["error"].as_str().is_some_and(|text| return text.contains(reason)), "{refused}");
        }

        std::fs::write(&path, b"what is this").expect("write an unknown file");
        let unknown = ask(&path, &json!({ "action": "verify" }));
        assert!(unknown["error"].as_str().is_some_and(|reason| return reason.contains("77686174")), "{unknown}");
        std::fs::remove_dir_all(&folder).expect("remove the fixture folder");
    }

    #[test]
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn a_refused_archive_answers_with_the_reason()
    {
        let folder = std::env::temp_dir().join(format!("sa-mod-manager-guest-archive-refusal-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("create the fixture folder");
        let encrypted = folder.join("common.rpf");
        let mut bytes = b"7FPR".to_vec();
        for field in [1u32, 16, 0x0FEF_FFFF]
        {
            bytes.extend(field.to_le_bytes());
        }
        std::fs::write(&encrypted, &bytes).expect("write the package");
        let packed = folder.join("chunks.vpp_pc");
        let mut bytes = vec![0u8; 2048];
        bytes[0..4].copy_from_slice(&0x5189_0ACEu32.to_le_bytes());
        bytes[4] = 4;
        bytes[0x14C] = 2;
        bytes[0x16C..0x170].fill(0xFF);
        std::fs::write(&packed, &bytes).expect("write the packfile");
        for (path, reason) in [(&encrypted, "encrypted"), (&packed, "condensed")]
        {
            for action in ["verify", "plan_replace"]
            {
                let answer = ask(path, &json!({
                    "action": action,
                    "edits": [{ "entry": "a.txt", "payload_bytes": 3, "payload_head_hex": "6e6577" }],
                }));
                assert!(answer["error"].as_str().is_some_and(|text| return text.contains(reason)), "{answer}");
            }
        }
        std::fs::remove_dir_all(&folder).expect("remove the fixture folder");
    }
}
