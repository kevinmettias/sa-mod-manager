//! Version 7 packages (GTA V): listing, and replacing files.
//!
//! The layout was checked against packages made by mod tools: a 16-byte
//! header, 16-byte table rows, the names, then file data in 512-byte blocks.
//! Files may lie in any order and with unused blocks between them, so a
//! replacement changes one table row and the data of one file. Nothing else
//! moves.

mod contents;
#[cfg(test)]
mod tests;

use std::io::{Read, Seek};

use sa_mod_manager_archive_plan::{
    ArchiveEntry, ArchiveListing, EditPlan, EditSegment, EditedEntry, EntryEdit, RangeReader, check_edits,
    read_u32,
};

use self::contents::{Contents, StoredFile, StoredKind};

const BLOCK: u64 = 512;
/// Blocks are counted in 23 bits: a package cannot address data past 4 GiB.
const MAX_BLOCKS: u64 = 1 << 23;
/// A resource this large keeps its size in its own header, not in its row.
const OVERSIZED: u64 = 0xFF_FFFF;
/// The header of a resource file: magic, version and the two sizes a row repeats.
const RESOURCE_MAGIC: &[u8] = b"RSC7";
const RESOURCE_HEADER_BYTES: u64 = 16;

pub(super) fn list<R: Read + Seek>(reader: &mut RangeReader<R>) -> Result<ArchiveListing, String>
{
    return Ok(listing_of(&Contents::read(reader)?));
}

fn listing_of(contents: &Contents) -> ArchiveListing
{
    let entries = contents
        .files
        .iter()
        .map(|file| {
            return ArchiveEntry {
                name: file.path.clone(),
                offset: file.offset,
                length: file.length,
                packed: file.packed,
            };
        })
        .collect();
    return ArchiveListing { entries, problems: Vec::new() }.with_shared_checks();
}

/// Where one edit's file goes in the new package.
struct Placed
{
    edit: usize,
    offset: u64,
    /// The new file's own end.
    data_end: u64,
    /// Where stored data goes on: zeroes fill the space up to it.
    filled_end: u64,
}

/// A file that fits the space it already has stays there. A larger one goes
/// behind everything else, in the order of the edits, and its old blocks stay
/// unused, as mod tools leave them. Only the blocks an edit's own file had
/// count as its space: those another edit leaves behind are not filled.
pub(super) fn plan_edits<R: Read + Seek>(
    reader: &mut RangeReader<R>,
    edits: &[EntryEdit<'_>],
) -> Result<EditPlan, String>
{
    check_edits(edits)?;
    let contents = Contents::read(reader)?;
    if let Some(problem) = listing_of(&contents).first_problem()
    {
        return Err(format!("the RPF package is damaged: {problem}"));
    }
    let package_end = reader.length();
    let mut starts: Vec<u64> = contents
        .files
        .iter()
        .filter(|file| return file.length > 0)
        .map(|file| return file.offset)
        .collect();
    starts.sort_unstable();
    let mut table = contents.table().to_vec();
    let mut entries = Vec::with_capacity(edits.len());
    let mut in_place = Vec::new();
    let mut moved = Vec::new();
    for (index, edit) in edits.iter().enumerate()
    {
        let target = find_file(&contents, edit.entry)?;
        let fields = RowFields::for_payload(target, edit)?;
        entries.push(EditedEntry { name: target.path.clone(), replaced: true });
        let slot_end = starts.iter().copied().find(|start| return *start > target.offset);
        let data_end = target.offset.checked_add(edit.length).ok_or_else(too_large)?;
        let fits = target.length > 0 && slot_end.is_none_or(|slot_end| return data_end <= slot_end);
        if !fits
        {
            moved.push((index, target, fields));
            continue;
        }
        contents.write_row(&mut table, target, target.offset, &fields)?;
        let filled_end = match slot_end
        {
            Some(slot_end) => slot_end,
            // The last file of the package may end it: it never shrinks.
            None => align_up(data_end)?.max(package_end),
        };
        in_place.push(Placed { edit: index, offset: target.offset, data_end, filled_end });
    }
    in_place.sort_by_key(|placed| return placed.offset);
    let kept_end = in_place.last().map_or(package_end, |placed| return placed.filled_end.max(package_end));
    let mut free = align_up(kept_end)?;
    let mut appended = Vec::with_capacity(moved.len());
    for (index, target, fields) in moved
    {
        contents.write_row(&mut table, target, free, &fields)?;
        let edit = edits.get(index).ok_or_else(too_large)?;
        let data_end = free.checked_add(edit.length).ok_or_else(too_large)?;
        let filled_end = align_up(data_end)?;
        appended.push(Placed { edit: index, offset: free, data_end, filled_end });
        free = filled_end;
    }
    let mut plan = EditPlan { prefix: table, segments: Vec::new(), entries };
    let mut written = contents.table_bytes();
    for placed in in_place.iter().chain(&appended)
    {
        // The package's own bytes up to the file, then zeroes where it ended
        // before the block the file starts on.
        let kept = placed.offset.min(package_end).max(written);
        plan.push(EditSegment::Source { offset: written, length: kept.saturating_sub(written) });
        plan.push(EditSegment::Zero { length: placed.offset.saturating_sub(kept) });
        plan.push(EditSegment::Payload {
            edit: placed.edit,
            offset: 0,
            length: placed.data_end.saturating_sub(placed.offset),
        });
        plan.push(EditSegment::Zero { length: placed.filled_end.saturating_sub(placed.data_end) });
        written = placed.filled_end;
    }
    plan.push(EditSegment::Source { offset: written, length: package_end.saturating_sub(written) });
    return Ok(plan);
}

fn find_file<'a>(contents: &'a Contents, path: &str) -> Result<&'a StoredFile, String>
{
    if let Some(file) = contents.files.iter().find(|file| return file.path.eq_ignore_ascii_case(path))
    {
        return Ok(file);
    }
    let lower = path.to_ascii_lowercase();
    let enclosing = contents
        .files
        .iter()
        .find(|file| return lower.starts_with(&format!("{}/", file.path.to_ascii_lowercase())));
    if let Some(enclosing) = enclosing
    {
        return Err(format!(
            "`{path}` lies inside `{}`, a package within this one; only a file of the outer package can be replaced",
            enclosing.path
        ));
    }
    return Err(format!(
        "the RPF package has no file `{path}`; files are replaced, never added"
    ));
}

/// The row fields that describe a file's data, for the file that takes its place.
struct RowFields
{
    kind: StoredKind,
    /// The stored size: zero for a file stored as it is, whose size is then in
    /// the row's second half.
    stored_bytes: u64,
    second_half: [u32; 2],
}

impl RowFields
{
    /// A resource must replace a resource and a plain file a plain file: the
    /// game chooses its loader by the row's kind.
    fn for_payload(target: &StoredFile, replacement: &EntryEdit<'_>) -> Result<Self, String>
    {
        if replacement.length == 0
        {
            return Err("an empty file cannot replace a file in an RPF package".to_string());
        }
        let is_resource = replacement.head.starts_with(RESOURCE_MAGIC);
        return match (target.kind, is_resource)
        {
            (StoredKind::Resource, true) => Self::for_resource(target, replacement),
            (StoredKind::Resource, false) => Err(format!(
                "`{}` is a resource in the RPF package, and its replacement has no RSC7 header",
                target.path
            )),
            (StoredKind::Plain, true) => Err(format!(
                "`{}` is not a resource in the RPF package, and its replacement is one",
                target.path
            )),
            (StoredKind::Plain, false) => Ok(Self {
                kind: StoredKind::Plain,
                stored_bytes: 0,
                second_half: [u32::try_from(replacement.length).map_err(|_| return too_large())?, 0],
            }),
        };
    }

    fn for_resource(target: &StoredFile, replacement: &EntryEdit<'_>) -> Result<Self, String>
    {
        if replacement.length < RESOURCE_HEADER_BYTES
        {
            return Err(format!("the replacement of `{}` ends inside its RSC7 header", target.path));
        }
        if replacement.length >= OVERSIZED
        {
            return Err(format!(
                "the replacement of `{}` is {} bytes; a resource of 16 MiB or more needs its header rewritten, which is not supported",
                target.path, replacement.length
            ));
        }
        let version = read_u32(replacement.head, 4)?;
        let system = read_u32(replacement.head, 8)?;
        let graphics = read_u32(replacement.head, 12)?;
        // The version is spelled again in the top four bits of both sizes.
        let spelled = ((system >> 28) << 4) | (graphics >> 28);
        if version != spelled
        {
            return Err(format!(
                "the replacement of `{}` has a damaged RSC7 header (version {version}, sizes for version {spelled})",
                target.path
            ));
        }
        return Ok(Self {
            kind: StoredKind::Resource,
            stored_bytes: replacement.length,
            second_half: [system, graphics],
        });
    }
}

fn align_up(value: u64) -> Result<u64, String>
{
    return value.checked_next_multiple_of(BLOCK).ok_or_else(too_large);
}

fn too_large() -> String
{
    return "the RPF package's sizes are too large to address".to_string();
}
