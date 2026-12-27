//! The archives this game keeps its models in: `VER2` sector archives (`.img`).

use sa_mod_manager_archive_plan::{
    ArchiveEntry, ArchiveListing, EditPlan, EditSegment, EditedEntry, EntryEdit, check_edits,
};
use sa_mod_manager_gta_sa_img::edit_plan as sector_archive;
use sa_mod_manager_wasm_codec_guest::archive_format::{self, ArchiveFormat, OpenArchive};
use serde_json::Value;

const MAGIC: &[u8] = b"VER2";
const SECTOR_BYTES: u64 = 2048;

const FORMATS: &[ArchiveFormat] = &[ArchiveFormat {
    recognises: |head| return head.starts_with(MAGIC),
    list,
    plan,
    remove: Some(remove),
}];

pub(super) fn answer(request: &Value) -> Value
{
    return archive_format::answer(request, FORMATS);
}

fn list(archive: &mut OpenArchive) -> Result<ArchiveListing, String>
{
    let info = sa_mod_manager_gta_sa_img::inspect_img_archive(&archive.path, usize::MAX, None)
        .map_err(|error| return error.to_string())?;
    let verification = sa_mod_manager_gta_sa_img::verify_img_archive(&archive.path)
        .map_err(|error| return error.to_string())?;
    let entries = info
        .sample
        .into_iter()
        .map(|entry| {
            return ArchiveEntry {
                offset: u64::from(entry.offset_sectors).saturating_mul(SECTOR_BYTES),
                length: entry.bytes,
                packed: false,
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

fn plan(archive: &mut OpenArchive, edits: &[EntryEdit<'_>]) -> Result<EditPlan, String>
{
    check_edits(edits)?;
    let files: Vec<sector_archive::EntryFile<'_>> = edits
        .iter()
        .map(|edit| return sector_archive::EntryFile { entry: edit.entry, bytes: edit.length })
        .collect();
    return sector_archive::plan_edits(&archive.path, &files)
        .map(plan_of)
        .map_err(|error| return error.to_string());
}

fn remove(archive: &mut OpenArchive, entry: &str) -> Result<EditPlan, String>
{
    return sector_archive::plan_without(&archive.path, entry)
        .map(plan_of)
        .map_err(|error| return error.to_string());
}

fn plan_of(planned: sector_archive::EditPlan) -> EditPlan
{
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
    return plan;
}
