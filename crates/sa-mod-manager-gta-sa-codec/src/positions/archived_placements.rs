//! What the binary placement files in the game's archive hold: the objects of the
//! map and the parked cars around the player.
//! Sources and checks: `docs/formats/gta-sa-progress.md`, "Vehicle jobs" and "Burglary".

use crate::archive::{MAIN_ARCHIVE, ReadArchive, entries_of};
use crate::{CodecError, read_u32};

/// The files of the archive that the game loads around the player. The few others
/// come and go with the story.
const STREAMED: &str = "_stream";
const PLACEMENTS: &str = ".ipl";
const HEADER_BYTES: usize = 76;

/// One kind of record in such a file.
pub(super) struct Section
{
    /// What it holds, for the user to read.
    what: &'static str,
    /// Where the header says how many there are, and where they start.
    count_offset: usize,
    start_offset: usize,
    record_bytes: usize,
}

/// Place (3), rotation (4), model, interior and the object for the distance, four
/// bytes each.
pub(super) const OBJECT_BYTES: usize = 40;
pub(super) const OBJECTS: Section =
    Section { what: "objects", count_offset: 4, start_offset: 28, record_bytes: OBJECT_BYTES };

pub(super) const PARKED_CAR_BYTES: usize = 48;
pub(super) const PARKED_CARS: Section =
    Section { what: "parked cars", count_offset: 20, start_offset: 60, record_bytes: PARKED_CAR_BYTES };

/// The records of one kind in all placement files of the main archive, one after
/// the other as the files hold them. Only these parts of the archive are read.
pub(super) fn archived_records(read: ReadArchive<'_>, section: &Section) -> Result<Vec<u8>, CodecError>
{
    return archived_records_in(MAIN_ARCHIVE, read, section);
}

/// The same for the archive with this path.
pub(super) fn archived_records_in(archive: &str, read: ReadArchive<'_>, section: &Section) -> Result<Vec<u8>, CodecError>
{
    let files = entries_of(archive, read, |name| {
        let name = name.to_ascii_lowercase();
        return name.contains(STREAMED) && name.ends_with(PLACEMENTS);
    })?;
    let mut records = Vec::new();
    for file in files
    {
        let part = |offset: usize, length: usize| {
            let end = offset.checked_add(length).filter(|end| return *end <= file.length)?;
            let start = end.checked_sub(length)?;
            return read(file.offset.checked_add(u64::try_from(start).ok()?)?, length);
        };
        // The game reads nothing of this kind from a file in the text format.
        let Some(header) = part(0, HEADER_BYTES).filter(|header| return header.starts_with(b"bnry")) else
        {
            continue;
        };
        let found = section.place(&header).and_then(|(offset, length)| return part(offset, length));
        records.extend(found.ok_or_else(|| {
            return CodecError::new(format!("the {} of `{}` in the archive are cut short", section.what, file.name));
        })?);
    }
    return Ok(records);
}

impl Section
{
    /// Where a file keeps these records, and how many bytes.
    fn place(&self, header: &[u8]) -> Option<(usize, usize)>
    {
        let number = |offset: usize| return usize::try_from(read_u32(header, offset)?).ok();
        return Some((number(self.start_offset)?, number(self.count_offset)?.checked_mul(self.record_bytes)?));
    }
}
