//! Whether an edited save differs from the one before it only where something was
//! meant to change.

use crate::capabilities::save_layout::annotated::{AnnotatedField, AnnotatedLayout, Endian};

/// How many bytes that changed on their own are named.
const TOLD_AT_MOST: usize = 5;

/// Bytes of a decoded save that a change may touch.
#[derive(Clone, Debug)]
pub(super) struct BytePlace
{
    pub(super) address: String,
    from: usize,
    length: usize,
    /// Which bits of each byte, for a field that shares its bytes with others.
    masks: Option<Vec<u8>>,
}

impl BytePlace
{
    pub(super) fn of_field(field: &AnnotatedField, endian: Endian) -> Self
    {
        let mask = field.bits.and_then(|bits| return bits.mask());
        let masks = mask.map(|mask| {
            let mut bytes: Vec<u8> = mask.to_le_bytes().into_iter().take(field.length).collect();
            if endian == Endian::Big
            {
                bytes.reverse();
            }
            return bytes;
        });
        return Self { address: field.path.clone(), from: field.offset, length: field.length, masks };
    }

    pub(super) fn of_bytes(address: String, from: usize, length: usize) -> Self
    {
        return Self { address, from, length, masks: None };
    }

    pub(super) fn meets(&self, from: usize, length: usize) -> bool
    {
        return self.from < from.saturating_add(length) && from < self.from.saturating_add(self.length);
    }

    /// Whether a bit of the save belongs to both.
    pub(super) fn shares_bits_with(&self, other: &Self) -> bool
    {
        let end = self.from.saturating_add(self.length).min(other.from.saturating_add(other.length));
        return (self.from.max(other.from)..end).any(|at| return self.mask_at(at) & other.mask_at(at) != 0);
    }

    /// Which bits of the byte at `at` it may change.
    fn mask_at(&self, at: usize) -> u8
    {
        let Some(index) = at.checked_sub(self.from).filter(|index| return *index < self.length) else
        {
            return 0;
        };
        return self.masks.as_ref().map_or(u8::MAX, |masks| return masks.get(index).copied().unwrap_or(u8::MAX));
    }
}

/// What changed in a save that nobody asked for, in words. The bytes are the
/// decoded ones, in which the fields lie.
///
/// Where the codec of a save writes along what else the game keeps about a change,
/// the package names the fields that this can reach; every other field stays held.
/// Which bytes without a field belong to the change only that codec knows.
pub(super) fn stray_changes(
    old: &[u8],
    after: (&[u8], &AnnotatedLayout),
    asked: &[BytePlace],
) -> Vec<String>
{
    let (new, layout) = after;
    if old.len() != new.len()
    {
        return vec![format!("The edited save is {} bytes long and not {}.", new.len(), old.len())];
    }
    let is_checksum = |at: usize| {
        return layout.checksum.as_ref().is_some_and(|checksum| return (checksum.store.from..checksum.store.to).contains(&at));
    };
    let mut told: Vec<String> = Vec::new();
    let mut more = 0usize;
    for (at, (old, new)) in old.iter().zip(new).enumerate()
    {
        let changed = old ^ new;
        if changed == 0 || is_checksum(at)
        {
            continue;
        }
        let allowed = asked.iter().fold(0u8, |mask, place| return mask | place.mask_at(at));
        if changed & !allowed == 0
        {
            continue;
        }
        let field = layout.fields.iter().find(|field| {
            return at >= field.offset && at < field.offset.saturating_add(field.length);
        });
        let is_of_codec = field.map_or_else(|| return layout.has_codec_writing_along(), |field| return layout.is_written_along(&field.path));
        if is_of_codec
        {
            continue;
        }
        let what = field.map_or_else(|| return format!("the byte at {at:#x}"), |field| return format!("`{}`", field.path));
        let sentence = format!("It would change {what} as well, which nobody asked for.");
        if told.contains(&sentence)
        {
            continue;
        }
        if told.len() < TOLD_AT_MOST
        {
            told.push(sentence);
        }
        else
        {
            more = more.saturating_add(1);
        }
    }
    if more > 0
    {
        told.push(format!("And {more} more bytes."));
    }
    return told;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::parse_save_layout;

    const LAYOUT: &str = r#"
[[format]]
id = "demo"
match = { size = 8 }
endian = "little"

[[format.field]]
path = "level"
at = 0
type = "u8"

[[format.field]]
path = "gifts.first"
at = 1
type = "bits"
length = 1
bit_offset = 0
bit_count = 1

[[format.field]]
path = "money"
at = 4
type = "u32"
"#;

    fn read(bytes: &[u8; 8]) -> AnnotatedLayout
    {
        return read_with(LAYOUT, bytes);
    }

    fn read_with(layout: &str, bytes: &[u8; 8]) -> AnnotatedLayout
    {
        let layout = parse_save_layout(layout).expect("parse the layout");
        return layout.match_file("demo", 8).expect("the format fits").interpret(bytes).expect("read the save");
    }

    fn stray(new: &[u8; 8], asked: &[&str]) -> Vec<String>
    {
        return stray_in(read(new), new, asked);
    }

    fn stray_in(after: AnnotatedLayout, new: &[u8; 8], asked: &[&str]) -> Vec<String>
    {
        let old = [1, 0, 0, 0, 9, 0, 0, 0];
        let places: Vec<BytePlace> = after
            .fields
            .iter()
            .filter(|field| return asked.contains(&field.path.as_str()))
            .map(|field| return BytePlace::of_field(field, after.endian))
            .collect();
        return stray_changes(&old, (new, &after), &places);
    }

    #[test]
    fn only_what_was_asked_for_may_change()
    {
        assert_eq!(stray(&[2, 0, 0, 0, 9, 0, 0, 0], &["level"]), Vec::<String>::new());
        assert_eq!(stray(&[2, 0, 0, 0, 7, 0, 0, 0], &["level"]), ["It would change `money` as well, which nobody asked for."]);
        assert_eq!(stray(&[1, 0, 5, 0, 9, 0, 0, 0], &["level"]), ["It would change the byte at 0x2 as well, which nobody asked for."]);
    }

    #[test]
    fn a_bit_beside_the_edited_one_counts_as_well()
    {
        assert_eq!(stray(&[1, 1, 0, 0, 9, 0, 0, 0], &["gifts.first"]), Vec::<String>::new());
        assert_eq!(stray(&[1, 3, 0, 0, 9, 0, 0, 0], &["gifts.first"]).len(), 1);
    }

    /// The codec may write what the package says, and bytes nobody has named; money
    /// that nobody asked for stays an error.
    #[test]
    fn a_codec_writes_along_only_what_the_package_names()
    {
        let coded = LAYOUT.replace("endian", "route = true\ndecode = \"demo.save\"\nencode = \"demo.save\"\nwritten_along = [\"gifts.*\"]\nendian");
        let stray = |new: &[u8; 8]| return stray_in(read_with(&coded, new), new, &["level"]);
        assert_eq!(stray(&[2, 1, 5, 0, 9, 0, 0, 0]), Vec::<String>::new());
        assert_eq!(stray(&[2, 1, 5, 0, 7, 0, 0, 0]), ["It would change `money` as well, which nobody asked for."]);
    }

    #[test]
    fn a_save_of_another_length_is_not_the_same_save()
    {
        let before = read(&[0; 8]);
        let told = stray_changes(&[0; 8], (&[0; 9], &before), &[]);
        assert_eq!(told, ["The edited save is 9 bytes long and not 8."]);
    }
}
