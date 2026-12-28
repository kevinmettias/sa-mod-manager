//! Listing an uncompressed `VPP_PC` packfile and planning the replacement of
//! one of its entries, for version 4 (Saints Row 2) and version 6 (Saints Row:
//! The Third).
//!
//! The layout was read from both games' retail archives: a 0x800-byte header,
//! then the entry table, the names (version 4 keeps the extensions in a second
//! table) and the data, each starting on a 0x800 boundary. Entries lie in table
//! order, each on its own 0x800 boundary. Only an archive that has exactly this
//! layout is planned: anything else is refused with what differs, because a
//! wrong table makes the game read another entry's bytes.

mod format_version;
mod layout;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;
use std::io::{Read, Seek};

use sa_mod_manager_archive_plan::{
    ArchiveEntry, ArchiveListing, EditPlan, EditSegment, EditedEntry, EntryEdit, RangeReader, ReplacePlan,
    Replacement, check_edits,
};

use self::layout::{PackfileLayout, align_up};

/// Whether an archive starts as a packfile does.
pub fn is_packfile(head: &[u8]) -> bool
{
    return head.starts_with(&format_version::MAGIC.to_le_bytes());
}

/// Every entry of a packfile with the bytes stored for it.
///
/// # Errors
/// When the archive is compressed, condensed or not laid out as described above.
pub fn list_packfile<R: Read + Seek>(reader: &mut RangeReader<R>) -> Result<ArchiveListing, String>
{
    return Ok(listing_of(&PackfileLayout::read(reader)?));
}

fn listing_of(layout: &PackfileLayout) -> ArchiveListing
{
    let entries = layout
        .entries
        .iter()
        .map(|entry| {
            return ArchiveEntry {
                name: entry.name.clone(),
                offset: layout.data_offset.saturating_add(entry.offset),
                length: entry.length,
                // An archive with packed entries is not listed at all.
                packed: false,
            };
        })
        .collect();
    return ArchiveListing { entries, problems: Vec::new() }.with_shared_checks();
}

/// How to write the packfile with one entry replaced.
///
/// # Errors
/// As [`plan_packfile_edits`].
pub fn plan_packfile_replacement<R: Read + Seek>(
    reader: &mut RangeReader<R>,
    replacement: &Replacement<'_>,
) -> Result<ReplacePlan, String>
{
    let Replacement { entry, length, head } = *replacement;
    return plan_packfile_edits(reader, &[EntryEdit { entry, length, head }])?.into_single();
}

/// How to write the packfile with entries replaced, all in one rewrite. Every
/// other entry keeps its bytes; the ones behind a replaced entry move by whole
/// 0x800 blocks.
///
/// # Errors
/// When the archive is refused, does not hold an entry, or would grow past what
/// its fields can address, and when two edits name one entry.
pub fn plan_packfile_edits<R: Read + Seek>(
    reader: &mut RangeReader<R>,
    edits: &[EntryEdit<'_>],
) -> Result<EditPlan, String>
{
    check_edits(edits)?;
    let layout = PackfileLayout::read(reader)?;
    if let Some(problem) = listing_of(&layout).first_problem()
    {
        return Err(format!("the packfile is damaged: {problem}"));
    }
    let mut lengths: Vec<u64> = layout.entries.iter().map(|entry| return entry.length).collect();
    let mut entries = Vec::with_capacity(edits.len());
    // By place in the table, which is the order of the data too.
    let mut targets = BTreeMap::new();
    for (index, edit) in edits.iter().enumerate()
    {
        let (target, entry) = layout
            .entries
            .iter()
            .enumerate()
            .find(|(_, entry)| return entry.name.eq_ignore_ascii_case(edit.entry))
            .ok_or_else(|| {
                return format!(
                    "the packfile has no entry named `{}`; entries are replaced, never added",
                    edit.entry
                );
            })?;
        if edit.length == 0
        {
            return Err("an empty file cannot replace a packfile entry".to_string());
        }
        if let Some(length) = lengths.get_mut(target)
        {
            *length = edit.length;
        }
        entries.push(EditedEntry { name: entry.name.clone(), replaced: true });
        targets.insert(target, (index, edit.length, entry.offset));
    }
    let (prefix, data_end) = layout.prefix_for(&lengths)?;
    let mut plan = EditPlan { prefix, segments: Vec::new(), entries };
    // Entries between two targets, with their padding, are one unchanged block.
    let mut copied = layout.data_offset;
    for (target, (edit, length, offset)) in targets
    {
        let start = layout.data_offset.saturating_add(offset);
        plan.push(EditSegment::Source { offset: copied, length: start.saturating_sub(copied) });
        plan.push(EditSegment::Payload { edit, offset: 0, length });
        match layout.entries.get(target.saturating_add(1))
        {
            Some(following) =>
            {
                plan.push(EditSegment::Zero { length: align_up(length)?.saturating_sub(length) });
                copied = layout.data_offset.saturating_add(following.offset);
            }
            None =>
            {
                plan.push(EditSegment::Zero {
                    length: layout.version.file_end(data_end)?.saturating_sub(data_end),
                });
                copied = reader.length();
            }
        }
    }
    plan.push(EditSegment::Source { offset: copied, length: reader.length().saturating_sub(copied) });
    return Ok(plan);
}
