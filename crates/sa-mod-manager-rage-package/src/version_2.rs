//! Version 2 and 3 packages (GTA IV and its episodes): listing only.
//!
//! The game's own packages, and every modded one that was available to check,
//! have an encrypted table of contents, so an unencrypted package written here
//! could not be compared with one the game is known to load. A replacement is
//! therefore always refused.

use std::io::{Read, Seek};

use sa_mod_manager_archive_plan::{ArchiveEntry, ArchiveListing, EditPlan, RangeReader, read_u32};

const HEADER_BYTES: u64 = 20;
const TABLE_AT: u64 = 0x800;
const ROW_BYTES: usize = 16;
const TABLE_SIZE_AT: usize = 4;
const COUNT_AT: usize = 8;
const ENCRYPTION_AT: usize = 16;
const FOLDER_BIT: u32 = 0x8000_0000;
const FOLDER_COUNT_MASK: u32 = 0x0FFF_FFFF;
/// Both bits set mark a resource, whose offset keeps its type in the low byte.
const RESOURCE_BITS: u32 = 0xC000_0000;
const RESOURCE_OFFSET_MASK: u32 = 0x7FFF_FF00;
const COMPRESSED_BIT: u32 = 0x4000_0000;

/// How a package names its files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Names
{
    /// Version 2: an offset into the table's names.
    Text,
    /// Version 3: a hash of the name; the name itself is not stored.
    Hashed,
}

pub(super) fn list<R: Read + Seek>(
    reader: &mut RangeReader<R>,
    names: Names,
) -> Result<ArchiveListing, String>
{
    let header = readable_header(reader)?;
    let table = reader.read(TABLE_AT, u64::from(read_u32(&header, TABLE_SIZE_AT)?))?;
    let rows = usize::try_from(read_u32(&header, COUNT_AT)?).map_err(|_| return damaged())?;
    let names_at = rows.checked_mul(ROW_BYTES).filter(|end| return *end <= table.len()).ok_or_else(damaged)?;
    let text = table.get(names_at..).unwrap_or_default();
    let mut seen = vec![false; rows];
    let mut entries = Vec::new();
    let mut folders = vec![(0usize..1usize, String::new())];
    while let Some((children, path)) = folders.pop()
    {
        for row in children
        {
            match seen.get_mut(row)
            {
                Some(seen) if !*seen => *seen = true,
                _ => return Err(damaged()),
            }
            let row_at = row.checked_mul(ROW_BYTES).ok_or_else(damaged)?;
            let field = |index: usize| return read_u32(&table, row_at.saturating_add(index.saturating_mul(4)));
            let place = field(2)?;
            let is_root = row == 0;
            let name = if is_root { String::new() } else { file_name(names, text, field(0)?)? };
            let full = if path.is_empty() { name } else { format!("{path}/{name}") };
            if place & FOLDER_BIT != 0
            {
                let first = usize::try_from(place & !FOLDER_BIT).map_err(|_| return damaged())?;
                let count = usize::try_from(field(3)? & FOLDER_COUNT_MASK).map_err(|_| return damaged())?;
                let end = first.checked_add(count).filter(|end| return *end <= rows).ok_or_else(damaged)?;
                folders.push((first..end, full));
                continue;
            }
            if is_root
            {
                return Err(damaged());
            }
            entries.push(stored_file(full, field(1)?, place, field(3)?));
        }
    }
    let mut listing = ArchiveListing { entries, problems: Vec::new() }.with_shared_checks();
    let past_end: Vec<String> = listing
        .entries
        .iter()
        .filter(|entry| return entry.offset.saturating_add(entry.length) > reader.length())
        .map(|entry| return format!("the data of `{}` lies outside the RPF package", entry.name))
        .collect();
    listing.problems.extend(past_end);
    return Ok(listing);
}

/// Refuse to write, naming the encryption first when that is what stops it.
pub(super) fn refuse_replacement<R: Read + Seek>(reader: &mut RangeReader<R>) -> Result<EditPlan, String>
{
    readable_header(reader)?;
    return Err(
        "an RPF package of version 2 or 3 is not rewritten: no unencrypted package of these versions was available to confirm what the game accepts"
            .to_string(),
    );
}

fn readable_header<R: Read + Seek>(reader: &mut RangeReader<R>) -> Result<Vec<u8>, String>
{
    let header = reader.read(0, HEADER_BYTES)?;
    if read_u32(&header, ENCRYPTION_AT)? != 0
    {
        return Err(
            "the RPF package's table of contents is encrypted; an encrypted package is neither listed nor rewritten"
                .to_string(),
        );
    }
    return Ok(header);
}

fn stored_file(name: String, size: u32, place: u32, flags: u32) -> ArchiveEntry
{
    if flags & RESOURCE_BITS == RESOURCE_BITS
    {
        return ArchiveEntry {
            name,
            offset: u64::from(place & RESOURCE_OFFSET_MASK),
            length: u64::from(size),
            packed: false,
        };
    }
    return ArchiveEntry {
        name,
        offset: u64::from(place),
        length: u64::from(flags & !COMPRESSED_BIT),
        packed: flags & COMPRESSED_BIT != 0,
    };
}

fn file_name(names: Names, text: &[u8], field: u32) -> Result<String, String>
{
    if names == Names::Hashed
    {
        return Ok(format!("{field:08x}"));
    }
    let rest = usize::try_from(field)
        .ok()
        .and_then(|offset| return text.get(offset..))
        .ok_or_else(damaged)?;
    return rest
        .iter()
        .position(|byte| return *byte == 0)
        .and_then(|end| return rest.get(..end))
        .and_then(|name| return std::str::from_utf8(name).ok())
        .filter(|name| return !name.is_empty() && !name.contains(['/', '\\']))
        .map(str::to_string)
        .ok_or_else(damaged);
}

fn damaged() -> String
{
    return "the RPF package's table of contents is damaged".to_string();
}

#[cfg(test)]
mod tests
{
    use super::*;
    use sa_mod_manager_archive_plan::Replacement;
    use std::io::Cursor;

    /// A version 2 package holding `common/a.txt` and the resource `b.wtd`.
    fn package(encryption: u32) -> Vec<u8>
    {
        let names = b"/\0common\0a.txt\0b.wtd\0";
        let rows: [[u32; 4]; 4] = [
            [0, 0, FOLDER_BIT | 1, 2],
            [2, 0, FOLDER_BIT | 3, 1],
            [15, 16, 0x1800 | 0x08, RESOURCE_BITS | 0x11],
            [9, 5, 0x1000, 5],
        ];
        let table: Vec<u8> = rows
            .iter()
            .flatten()
            .flat_map(|field| return field.to_le_bytes())
            .chain(names.iter().copied())
            .collect();
        let mut bytes = b"RPF2".to_vec();
        for field in [table.len() as u32, rows.len() as u32, 0, encryption]
        {
            bytes.extend(field.to_le_bytes());
        }
        bytes.resize(0x800, 0);
        bytes.extend(table);
        bytes.resize(0x1000, 0);
        bytes.extend(b"plain");
        bytes.resize(0x1800, 0);
        bytes.extend(b"RSC\x05resource-data");
        return bytes;
    }

    fn reader(bytes: Vec<u8>) -> RangeReader<Cursor<Vec<u8>>>
    {
        let length = bytes.len() as u64;
        return RangeReader::new(Cursor::new(bytes), length);
    }

    #[test]
    fn an_unencrypted_package_is_listed_and_never_rewritten()
    {
        let mut reader = reader(package(0));
        let mut listing = crate::list_rage_package(&mut reader).expect("list the package");
        listing.entries.sort_by(|left, right| return left.name.cmp(&right.name));
        assert!(listing.problems.is_empty(), "{:?}", listing.problems);
        assert_eq!(
            listing.entries,
            vec![
                ArchiveEntry { name: "b.wtd".to_string(), offset: 0x1800, length: 16, packed: false },
                ArchiveEntry { name: "common/a.txt".to_string(), offset: 0x1000, length: 5, packed: false },
            ]
        );
        let replacement = Replacement { entry: "common/a.txt", length: 3, head: b"new" };
        let error = crate::plan_rage_package_replacement(&mut reader, &replacement).expect_err("never written");
        assert!(error.contains("not rewritten"), "{error}");
    }

    #[test]
    fn an_encrypted_table_is_the_reason_given()
    {
        let mut reader = reader(package(u32::MAX));
        let listed = crate::list_rage_package(&mut reader).expect_err("the table cannot be read");
        assert!(listed.contains("encrypted"), "{listed}");
        let replacement = Replacement { entry: "common/a.txt", length: 3, head: b"new" };
        let planned = crate::plan_rage_package_replacement(&mut reader, &replacement).expect_err("never written");
        assert!(planned.contains("encrypted"), "{planned}");
    }
}
