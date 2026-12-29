//! A program as a file: which bytes of it the system puts at which address, so that an address from a
//! disassembler or from a running program can be found in the file, and the other way round.

use crate::Width;

mod loading;

pub use self::loading::{ImportSlot, Moved};

const HEADER_POINTER: usize = 0x3C;
const SIGNATURE: &[u8] = b"PE\0\0";
const FILE_HEADER_BYTES: usize = 20;
const SECTION_BYTES: usize = 40;
const HOLDS_CODE: u32 = 0x2000_0020;
const CAN_BE_WRITTEN: u32 = 0x8000_0000;
/// No program has more tables than this.
const MOST_TABLES: usize = 16;

/// A part of a program with a name of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section
{
    pub name: String,
    /// Where the system puts it, when the program is where it was built for.
    pub address: u64,
    pub size: u64,
    /// Where it begins in the file, and how much of it is there.
    pub place: u64,
    pub held: u64,
    pub is_code: bool,
    /// The program itself changes what stands there.
    pub is_writable: bool,
}

/// How a Windows program is laid out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image
{
    pub width: Width,
    /// The address it was built for.
    pub base: u64,
    /// Where it begins to run.
    pub entry: u64,
    pub sections: Vec<Section>,
    /// Where its tables are, counted from its beginning, and how long each is.
    tables: Vec<(u32, u32)>,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16>
{
    return Some(u16::from_le_bytes(*bytes.get(at..)?.first_chunk()?));
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32>
{
    return Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?));
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64>
{
    return Some(u64::from_le_bytes(*bytes.get(at..)?.first_chunk()?));
}

impl Image
{
    /// Read the layout out of the beginning of the file; its first 4096 bytes are enough for most.
    /// Nothing when it is no program of Windows.
    #[must_use]
    pub fn of(file: &[u8]) -> Option<Self>
    {
        if !file.starts_with(b"MZ")
        {
            return None;
        }
        let header = file.get(usize::try_from(u32_at(file, HEADER_POINTER)?).ok()?..)?;
        let header = header.strip_prefix(SIGNATURE)?;
        let count = usize::from(u16_at(header, 2)?);
        let optional_bytes = usize::from(u16_at(header, 16)?);
        let optional = header.get(FILE_HEADER_BYTES..)?;
        let (width, base, tables_at) = match u16_at(optional, 0)?
        {
            0x10B => (Width::Bits32, u64::from(u32_at(optional, 28)?), 92),
            0x20B => (Width::Bits64, u64_at(optional, 24)?, 108),
            _ => return None,
        };
        let entry = base.checked_add(u64::from(u32_at(optional, 16)?))?;
        let rows = optional.get(optional_bytes..)?.chunks_exact(SECTION_BYTES).take(count);
        let sections: Vec<Section> = rows.filter_map(|row| return section(row, base)).collect();
        let tables = tables(optional.get(..optional_bytes).unwrap_or(optional), tables_at);
        return (sections.len() == count).then_some(Self { width, base, entry, sections, tables });
    }

    /// The address at which the byte at `place` of the file stands in the running program.
    #[must_use]
    pub fn address_of(&self, place: u64) -> Option<u64>
    {
        return self.sections.iter().find_map(|section| {
            let into = place.checked_sub(section.place).filter(|into| return *into < section.held.min(section.size))?;
            return section.address.checked_add(into);
        });
    }

    /// The place in the file of what stands at `address`. Nothing for memory that only the running program has.
    #[must_use]
    pub fn place_of(&self, address: u64) -> Option<u64>
    {
        return self.sections.iter().find_map(|section| {
            let into = address.checked_sub(section.address).filter(|into| return *into < section.held)?;
            return section.place.checked_add(into);
        });
    }

    #[must_use]
    pub fn section_at(&self, address: u64) -> Option<&Section>
    {
        return self.sections.iter().find(|section| {
            return address.checked_sub(section.address).is_some_and(|into| return into < section.size.max(section.held));
        });
    }
}

/// The list of tables, which begins with how many there are.
fn tables(optional: &[u8], at: usize) -> Vec<(u32, u32)>
{
    let rest = optional.get(at..).unwrap_or_default();
    let count = u32_at(rest, 0).and_then(|count| return usize::try_from(count).ok()).unwrap_or(0).min(MOST_TABLES);
    let rows = rest.get(4..).unwrap_or_default().chunks_exact(8).take(count);
    return rows.filter_map(|row| return Some((u32_at(row, 0)?, u32_at(row, 4)?))).collect();
}

fn section(row: &[u8], base: u64) -> Option<Section>
{
    let marks = u32_at(row, 36)?;
    let name = row.get(..8)?.split(|byte| return *byte == 0).next()?;
    let held = u64::from(u32_at(row, 16)?);
    let size = u64::from(u32_at(row, 8)?);
    return Some(Section {
        name: String::from_utf8_lossy(name).into_owned(),
        address: base.checked_add(u64::from(u32_at(row, 12)?))?,
        // Some old tools leave the size out, and it is then what the file has.
        size: if size == 0 { held } else { size },
        place: u64::from(u32_at(row, 20)?),
        held,
        is_code: marks & HOLDS_CODE != 0,
        is_writable: marks & CAN_BE_WRITTEN != 0,
    });
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    /// A program of 32 bits at 0x400000: code from 0x401000, 0x400 on in the file, and data of which the
    /// file has only the first part.
    pub(super) fn program() -> Vec<u8>
    {
        let mut file = vec![0; 0x800];
        file[..2].copy_from_slice(b"MZ");
        file[0x3C] = 0x80;
        let mut put = |at: usize, bytes: &[u8]| file[at..at + bytes.len()].copy_from_slice(bytes);
        put(0x80, SIGNATURE);
        put(0x86, &2u16.to_le_bytes());
        put(0x94, &0xE0u16.to_le_bytes());
        put(0x98, &0x10Bu16.to_le_bytes());
        put(0x98 + 16, &0x1010u32.to_le_bytes());
        put(0x98 + 28, &0x40_0000u32.to_le_bytes());
        put(0x98 + 92, &16u32.to_le_bytes());
        let table = 0x98 + 0xE0;
        for (index, (name, numbers)) in [
            (b".text\0\0\0", [0x180u32, 0x1000, 0x200, 0x400, 0, 0, 0, 0x6000_0020]),
            (b".data\0\0\0", [0x5000, 0x2000, 0x200, 0x600, 0, 0, 0, 0xC000_0040]),
        ]
        .into_iter()
        .enumerate()
        {
            put(table + index * SECTION_BYTES, name);
            let numbers: Vec<u8> = numbers.iter().flat_map(|number| return number.to_le_bytes()).collect();
            put(table + index * SECTION_BYTES + 8, &numbers);
        }
        return file;
    }

    #[test]
    fn an_address_is_found_in_the_file_and_the_other_way_round()
    {
        let image = Image::of(&program()).expect("a program");
        assert_eq!((image.width, image.base, image.entry), (Width::Bits32, 0x40_0000, 0x40_1010));
        assert_eq!(image.place_of(0x40_1010), Some(0x410));
        assert_eq!(image.address_of(0x410), Some(0x40_1010));
        assert_eq!(image.section_at(0x40_1010).map(|section| return (section.name.as_str(), section.is_code)), Some((".text", true)));
        assert_eq!(image.place_of(0x40_2300), None, "the file ends before this part of the data");
        assert_eq!(image.section_at(0x40_2300).map(|section| return section.name.as_str()), Some(".data"));
        assert_eq!(image.address_of(0x10), None, "the header is no part of a section");
    }

    #[test]
    fn a_file_that_is_no_program_has_no_layout()
    {
        assert_eq!(Image::of(b""), None);
        assert_eq!(Image::of(b"MZ"), None);
        assert_eq!(Image::of(&[0; 4096]), None);
        let mut cut = program();
        cut.truncate(0x98 + 0xE0 + 8);
        assert_eq!(Image::of(&cut), None, "its table of sections is cut off");
    }

    #[test]
    #[cfg(windows)]
    fn a_program_of_this_computer_is_read()
    {
        let path = std::env::current_exe().expect("this program");
        let file = std::fs::read(path).expect("it can be read");
        let image = Image::of(&file).expect("a program");
        let place = image.place_of(image.entry).expect("where it begins is in the file");
        assert_eq!(image.address_of(place), Some(image.entry));
        assert!(image.section_at(image.entry).is_some_and(|section| return section.is_code));
    }
}
