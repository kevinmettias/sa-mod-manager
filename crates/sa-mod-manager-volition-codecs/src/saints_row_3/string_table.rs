//! The texts the game shows, `.le_strings`. The Remastered has wider numbers in
//! the lists than the original ("The texts" in `docs/formats/saints-row-3-city.md`).

use crate::prelude::*;
use super::zone_objects::{name_hash, read_u64};

const MAGIC: u32 = 0xA84C_7F73;
const BUCKET_COUNT_AT: usize = 0x6;
const BUCKETS_AT: usize = 0xC;
/// No text of the game has more letters; a file that is cut off ends the search.
const LONGEST_TEXT: usize = 0x4000;

/// How many bytes the numbers of the lists have.
#[derive(Clone, Copy)]
enum Width
{
    Four,
    Eight,
}

impl Width
{
    const fn bytes(self) -> usize
    {
        return match self
        {
            Self::Four => 4,
            Self::Eight => 8,
        };
    }

    fn number(self, table: &[u8], at: usize) -> Option<usize>
    {
        return match self
        {
            Self::Four => usize::try_from(read_u32(table, at)?).ok(),
            Self::Eight => usize::try_from(read_u64(table, at)?).ok(),
        };
    }

    /// The first list begins where the buckets end, which tells the two apart.
    fn of(table: &[u8], buckets: usize) -> Option<Self>
    {
        return [Self::Eight, Self::Four].into_iter().find(|width| {
            let end = buckets.checked_mul(width.bytes()).and_then(|half| return half.checked_mul(2)?.checked_add(BUCKETS_AT));
            let first = BUCKETS_AT.checked_add(width.bytes()).and_then(|at| return width.number(table, at));
            return end.is_some() && first == end;
        });
    }
}

/// The text the game shows for a string id; none when the table lacks it.
#[must_use]
pub(super) fn shown_text(table: &[u8], id: &str) -> Option<String>
{
    if read_u32(table, 0)? != MAGIC
    {
        return None;
    }
    let hash = name_hash(id);
    let buckets = read_u16(table, BUCKET_COUNT_AT)?;
    let width = Width::of(table, usize::from(buckets))?;
    let bucket = usize::try_from(hash.checked_rem(u32::from(buckets))?).ok()?;
    let bucket_at = BUCKETS_AT.checked_add(bucket.checked_mul(width.bytes())?.checked_mul(2)?)?;
    let count = width.number(table, bucket_at)?;
    let list_at = width.number(table, bucket_at.checked_add(width.bytes())?)?;
    let list = table.get(list_at..list_at.checked_add(count.checked_mul(width.bytes())?)?)?;
    return list.chunks_exact(width.bytes()).find_map(|reference| {
        let (stored, text) = table.get(width.number(reference, 0)?..)?.split_first_chunk::<4>()?;
        return (u32::from_le_bytes(*stored) == hash).then(|| return text_of(text));
    });
}

/// UTF-16 up to a zero character.
fn text_of(bytes: &[u8]) -> String
{
    let letters: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .take(LONGEST_TEXT)
        .map(|letter| return u16::from_le_bytes(*letter))
        .take_while(|letter| return *letter != 0)
        .collect();
    return String::from_utf16_lossy(&letters);
}

/// A string table as the game has them, for the tests of what reads one.
#[cfg(test)]
pub(super) mod tables
{
    use super::*;

    /// Two buckets, with the wide numbers of the Remastered.
    pub(crate) fn string_table(texts: &[(&str, &str)]) -> Vec<u8>
    {
        return with_width(texts, Width::Eight);
    }

    pub(super) fn with_width(texts: &[(&str, &str)], width: Width) -> Vec<u8>
    {
        let number = |value: usize| -> Vec<u8> {
            let bytes = u64::try_from(value).expect("a small table").to_le_bytes();
            return bytes.get(..width.bytes()).expect("four or eight of them").to_vec();
        };
        let buckets: [Vec<&(&str, &str)>; 2] =
            [0, 1].map(|bucket| return texts.iter().filter(|(id, _)| return name_hash(id) % 2 == bucket).collect());
        let mut list_at = BUCKETS_AT.saturating_add(width.bytes().saturating_mul(4));
        let strings_at = list_at.saturating_add(width.bytes().saturating_mul(texts.len()));
        let mut table = MAGIC.to_le_bytes().to_vec();
        table.extend([1_u16, 2].into_iter().flat_map(u16::to_le_bytes));
        table.extend(u32::try_from(texts.len()).expect("a small table").to_le_bytes());
        for bucket in &buckets
        {
            table.extend([number(bucket.len()), number(list_at)].concat());
            list_at = list_at.saturating_add(width.bytes().saturating_mul(bucket.len()));
        }
        let mut strings = Vec::new();
        for (id, text) in buckets.iter().flatten()
        {
            table.extend(number(strings_at.saturating_add(strings.len())));
            strings.extend(name_hash(id).to_le_bytes());
            strings.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        }
        table.extend(strings);
        return table;
    }
}

#[cfg(test)]
mod tests
{
    use super::tables::with_width;
    use super::*;

    const TEXTS: [(&str, &str); 4] = [("HOOD_ONE", "FIRST STREET"), ("HOOD_TWO", "ZWEITE STRASSE"), ("HOOD_THREE", ""), ("HOOD_FOUR", "Ünter")];

    #[test]
    fn a_text_is_found_by_its_id_in_both_widths_and_any_case()
    {
        for width in [Width::Four, Width::Eight]
        {
            let table = with_width(&TEXTS, width);
            for (id, text) in TEXTS
            {
                assert_eq!(shown_text(&table, id).as_deref(), Some(text), "{id}, {} bytes", width.bytes());
            }
            assert_eq!(shown_text(&table, "hood_two").as_deref(), Some("ZWEITE STRASSE"));
            assert_eq!(shown_text(&table, "HOOD_FIVE"), None);
        }
    }

    #[test]
    fn a_file_that_is_no_table_or_is_cut_off_has_no_text()
    {
        let table = with_width(&TEXTS, Width::Eight);
        let start = table.get(..0x20).expect("the start of it");
        for file in [b"nothing of the kind".as_slice(), &[], start]
        {
            assert_eq!(shown_text(file, "HOOD_ONE"), None);
        }
    }
}
