//! The texts the game shows, `.le_strings`
//! (`docs/formats/saints-row-2-packfiles.md`, "The string tables").

use crate::prelude::*;

/// The English texts.
pub const ENGLISH_TEXT: &str = "static_us.le_strings";

const MAGIC: u32 = 0xA84C_7F73;
const BUCKET_COUNT_AT: usize = 0x6;
const BUCKETS_AT: usize = 0xC;
const BUCKET_SIZE: usize = 8;
const REFERENCE_SIZE: usize = 4;
/// No text of the game has more letters; a file that is cut off ends the search.
const LONGEST_TEXT: usize = 0x4000;

/// The text the game shows for a string id; none when the table lacks it.
#[must_use]
pub(super) fn shown_text(table: &[u8], id: &str) -> Option<String>
{
    if read_u32(table, 0)? != MAGIC
    {
        return None;
    }
    let hash = id_hash(id);
    let buckets = u32::from(read_u16(table, BUCKET_COUNT_AT)?);
    let bucket = usize::try_from(hash.checked_rem(buckets)?).ok()?;
    let bucket_at = BUCKETS_AT.checked_add(bucket.checked_mul(BUCKET_SIZE)?)?;
    let count = usize::try_from(read_u32(table, bucket_at)?).ok()?;
    let list_at = usize::try_from(read_u32(table, bucket_at.checked_add(REFERENCE_SIZE)?)?).ok()?;
    let list = table.get(list_at..list_at.checked_add(count.checked_mul(REFERENCE_SIZE)?)?)?;
    return list.as_chunks::<REFERENCE_SIZE>().0.iter().find_map(|reference| {
        let at = usize::try_from(u32::from_le_bytes(*reference)).ok()?;
        let (stored, text) = table.get(at..)?.split_first_chunk::<4>()?;
        return (u32::from_be_bytes(*stored) == hash).then(|| return text_of(text));
    });
}

/// UTF-16, high byte first, up to a zero character.
fn text_of(bytes: &[u8]) -> String
{
    let letters: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .take(LONGEST_TEXT)
        .map(|letter| return u16::from_be_bytes(*letter))
        .take_while(|letter| return *letter != 0)
        .collect();
    return String::from_utf16_lossy(&letters);
}

/// CRC-32 of the id in lower case, from 0 and without a last inversion.
fn id_hash(id: &str) -> u32
{
    const POLYNOMIAL: u32 = 0xEDB8_8320;
    return id.bytes().fold(0, |hash, letter| {
        let mixed = hash ^ u32::from(letter.to_ascii_lowercase());
        return (0..u8::BITS).fold(mixed, |hash, _| {
            return if hash & 1 == 1 { (hash >> 1) ^ POLYNOMIAL } else { hash >> 1 };
        });
    });
}

/// A string table as the game has them, for the tests of what reads one.
#[cfg(test)]
pub(super) mod tables
{
    use super::*;

    /// Everything in one bucket.
    pub(crate) fn string_table(texts: &[(&str, &str)]) -> Vec<u8>
    {
        let small = |number: usize| return u32::try_from(number).expect("a small table");
        let list_at = BUCKETS_AT.saturating_add(BUCKET_SIZE);
        let strings_at = list_at.saturating_add(texts.len().saturating_mul(REFERENCE_SIZE));
        let mut table = Vec::new();
        table.extend(MAGIC.to_le_bytes());
        table.extend([1_u16, 1].into_iter().flat_map(u16::to_le_bytes));
        table.extend([texts.len(), texts.len(), list_at].into_iter().flat_map(|number| return small(number).to_le_bytes()));
        let mut strings = Vec::new();
        for (id, text) in texts
        {
            table.extend(small(strings_at.saturating_add(strings.len())).to_le_bytes());
            strings.extend(id_hash(id).to_be_bytes());
            strings.extend(text.encode_utf16().chain([0]).flat_map(u16::to_be_bytes));
        }
        table.extend(strings);
        return table;
    }
}

#[cfg(test)]
mod tests
{
    use super::tables::string_table;
    use super::*;

    #[test]
    fn a_text_is_found_by_its_id_in_any_case()
    {
        let table = string_table(&[("HOOD_ONE", "First Street"), ("HOOD_TWO", "Zweite Straße"), ("HOOD_NONE", "")]);
        assert_eq!(shown_text(&table, "HOOD_ONE").as_deref(), Some("First Street"));
        assert_eq!(shown_text(&table, "hood_two").as_deref(), Some("Zweite Straße"));
        assert_eq!(shown_text(&table, "HOOD_NONE").as_deref(), Some(""));
        assert_eq!(shown_text(&table, "HOOD_THREE"), None);
    }

    #[test]
    fn the_hash_of_an_id_is_the_one_the_save_has_too()
    {
        assert_eq!(id_hash("CDs_sr2_city_01"), 0xF0E6_6C41);
    }

    #[test]
    fn a_file_that_is_no_table_or_is_cut_off_has_no_text()
    {
        let table = string_table(&[("HOOD_ONE", "First Street")]);
        for file in [b"nothing of the kind".as_slice(), &[], table.get(..0x14).expect("the start of it")]
        {
            assert_eq!(shown_text(file, "HOOD_ONE"), None);
        }
    }
}
