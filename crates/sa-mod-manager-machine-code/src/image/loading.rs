//! What the system does to a program when it loads it: it moves the addresses in it when the program does
//! not stand where it was built for, and it fills in where the functions of other files are. Both make
//! the running program differ from its file without anybody having changed it.

use super::{Image, Section, u16_at, u32_at, u64_at};
use crate::Width;

const IMPORTS: usize = 1;
const MOVES: usize = 5;
const IMPORT_ADDRESSES: usize = 12;
const LATE_IMPORTS: usize = 13;

const IMPORT_ROW_BYTES: u64 = 20;
const LATE_IMPORT_ROW_BYTES: u64 = 32;
/// More rows than this are something else that was read as a table.
const MOST_ROWS: u64 = 4096;
const MOST_FUNCTIONS: u64 = 65_536;
const LONGEST_NAME: usize = 260;

/// An address in the program that is moved together with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved
{
    pub address: u64,
    pub bytes: usize,
}

/// Where the system writes the address of a function of another file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportSlot
{
    pub address: u64,
    pub library: String,
}

impl Image
{
    /// Every address in the program that the system changes when it puts the program elsewhere.
    #[must_use]
    pub fn moved(&self, file: &[u8]) -> Vec<Moved>
    {
        let Some((address, size)) = self.table(MOVES) else
        {
            return Vec::new();
        };
        let mut rest = self.held_from(file, address).unwrap_or_default();
        rest = rest.get(..usize::try_from(size).unwrap_or(usize::MAX)).unwrap_or(rest);
        let mut found = Vec::new();
        while let (Some(page), Some(length)) = (u32_at(rest, 0), u32_at(rest, 4))
        {
            let Some(block) = usize::try_from(length).ok().filter(|length| return *length >= 8).and_then(|length| return rest.get(..length)) else
            {
                break;
            };
            for row in block.get(8..).unwrap_or_default().chunks_exact(2)
            {
                let row = u16_at(row, 0).unwrap_or(0);
                let bytes = match row >> 12
                {
                    3 => 4,
                    10 => 8,
                    _ => continue,
                };
                let into = u64::from(page).saturating_add(u64::from(row & 0xFFF));
                found.push(Moved { address: self.base.saturating_add(into), bytes });
            }
            rest = rest.get(block.len()..).unwrap_or_default();
        }
        return found;
    }

    /// Every place that the system fills with the address of a function of another file.
    #[must_use]
    pub fn import_slots(&self, file: &[u8]) -> Vec<ImportSlot>
    {
        let mut found = Vec::new();
        for (table, row_bytes, name_at, slots_at) in [(IMPORTS, IMPORT_ROW_BYTES, 12, 16), (LATE_IMPORTS, LATE_IMPORT_ROW_BYTES, 4, 12)]
        {
            let Some((address, _)) = self.table(table) else
            {
                continue;
            };
            for row in 0..MOST_ROWS
            {
                let at = address.saturating_add(row.saturating_mul(row_bytes));
                let number = |into: u64| return self.held_from(file, at.saturating_add(into)).and_then(|bytes| return u32_at(bytes, 0));
                let (Some(name), Some(slots)) = (number(name_at).filter(|name| return *name != 0), number(slots_at)) else
                {
                    break;
                };
                let library = self.text(file, self.base.saturating_add(u64::from(name)));
                self.slots_of_row(file, self.base.saturating_add(u64::from(slots)), &library, &mut found);
            }
        }
        return found;
    }

    /// The part of the program that the system set aside for the addresses of other files' functions.
    #[must_use]
    pub fn import_addresses(&self) -> Option<(u64, u64)>
    {
        return self.table(IMPORT_ADDRESSES);
    }

    /// The bytes of a section as they stand in memory when the program begins at `base` and nobody changed it.
    #[must_use]
    pub fn loaded(&self, file: &[u8], section: &Section, moved: &[Moved], base: u64) -> Vec<u8>
    {
        let length = usize::try_from(section.held.min(section.size)).unwrap_or(0);
        let held = self.held_from(file, section.address).unwrap_or_default();
        let mut bytes = held.get(..length).unwrap_or(held).to_vec();
        let by = base.wrapping_sub(self.base);
        if by == 0
        {
            return bytes;
        }
        for one in moved
        {
            let from = one.address.checked_sub(section.address).and_then(|from| return usize::try_from(from).ok());
            let Some(place) = from.and_then(|from| return bytes.get_mut(from..from.checked_add(one.bytes)?)) else
            {
                continue;
            };
            let mut eight = [0; 8];
            let Some(own) = eight.get_mut(..one.bytes) else
            {
                continue;
            };
            own.copy_from_slice(place);
            let there = u64::from_le_bytes(eight).wrapping_add(by).to_le_bytes();
            place.copy_from_slice(there.get(..one.bytes).unwrap_or_default());
        }
        return bytes;
    }

    fn slots_of_row(&self, file: &[u8], first: u64, library: &str, found: &mut Vec<ImportSlot>)
    {
        let step = u64::try_from(self.width.pointer_bytes()).unwrap_or(8);
        for index in 0..MOST_FUNCTIONS
        {
            let address = first.saturating_add(index.saturating_mul(step));
            let held = self.held_from(file, address);
            let there = held.and_then(|bytes| {
                return match self.width
                {
                    Width::Bits32 => u32_at(bytes, 0).map(u64::from),
                    Width::Bits64 => u64_at(bytes, 0),
                };
            });
            if there.is_none_or(|there| return there == 0)
            {
                return;
            }
            found.push(ImportSlot { address, library: library.to_string() });
        }
    }

    /// Where a table of the program is and how long it is.
    fn table(&self, index: usize) -> Option<(u64, u64)>
    {
        let (into, size) = *self.tables.get(index)?;
        return (into != 0 && size != 0).then(|| return (self.base.saturating_add(u64::from(into)), u64::from(size)));
    }

    fn held_from<'file>(&self, file: &'file [u8], address: u64) -> Option<&'file [u8]>
    {
        return file.get(usize::try_from(self.place_of(address)?).ok()?..);
    }

    fn text(&self, file: &[u8], address: u64) -> String
    {
        let bytes = self.held_from(file, address).unwrap_or_default().iter();
        let name: Vec<u8> = bytes.take(LONGEST_NAME).take_while(|byte| return **byte != 0).copied().collect();
        return String::from_utf8_lossy(&name).into_owned();
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::image::tests::program;

    /// The program of the other tests, with an address in its code that moves with it and one function of
    /// another file.
    fn with_tables() -> Vec<u8>
    {
        let mut file = program();
        let mut put = |at: usize, bytes: &[u8]| file[at..at + bytes.len()].copy_from_slice(bytes);
        let tables = 0x98 + 96;
        put(tables + IMPORTS * 8, &[0x2000u32.to_le_bytes(), 40u32.to_le_bytes()].concat());
        put(tables + MOVES * 8, &[0x2100u32.to_le_bytes(), 12u32.to_le_bytes()].concat());
        // An address 0x402000 in the code, 4 bytes in.
        put(0x404, &0x40_2000u32.to_le_bytes());
        put(0x700, &[0x1000u32.to_le_bytes(), 12u32.to_le_bytes()].concat());
        put(0x708, &[0x3004u16.to_le_bytes(), 0u16.to_le_bytes()].concat());
        // One row of imports: its name and its slots.
        put(0x60C, &0x2040u32.to_le_bytes());
        put(0x610, &0x2080u32.to_le_bytes());
        put(0x640, b"KERNEL32.dll\0");
        put(0x680, &0x2050u32.to_le_bytes());
        return file;
    }

    #[test]
    fn what_the_system_moves_and_fills_in_is_found()
    {
        let file = with_tables();
        let image = Image::of(&file).expect("a program");
        assert_eq!(image.moved(&file), [Moved { address: 0x40_1004, bytes: 4 }]);
        assert_eq!(image.import_slots(&file), [ImportSlot { address: 0x40_2080, library: "KERNEL32.dll".to_string() }]);
    }

    #[test]
    fn a_program_that_stands_elsewhere_has_its_addresses_moved()
    {
        let file = with_tables();
        let image = Image::of(&file).expect("a program");
        let moved = image.moved(&file);
        let code = &image.sections[0];
        let at_home = image.loaded(&file, code, &moved, image.base);
        assert_eq!(at_home[4..8], 0x40_2000u32.to_le_bytes());
        let elsewhere = image.loaded(&file, code, &moved, 0x1000_0000);
        assert_eq!(elsewhere[4..8], 0x1000_2000u32.to_le_bytes());
        assert_eq!(elsewhere[8..], at_home[8..], "and nothing else is touched");
    }

    #[test]
    fn a_program_without_tables_has_nothing_that_moves()
    {
        let file = program();
        let image = Image::of(&file).expect("a program");
        assert!(image.moved(&file).is_empty());
        assert!(image.import_slots(&file).is_empty());
        assert!(image.import_addresses().is_none());
    }
}
