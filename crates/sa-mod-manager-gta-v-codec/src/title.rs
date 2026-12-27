//! The title in the plaintext header, which carries the completion percentage
//! and the moment of the save as text: `... (50.8%) - 03/12/26 23:37:34`.

use crate::{HEADER_SIZE, TITLE_END, title_checksum};

const TITLE_AT: usize = 4;
const UNIT: usize = 2;

/// The digits after `SGTA5` in the name of a save.
const SLOT_DIGITS: usize = 4;

/// Whether `name` is a save of GTA V, such as `SGTA50003`.
pub fn is_save_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower
        .strip_prefix("sgta5")
        .is_some_and(|slot| return slot.len() == SLOT_DIGITS && slot.bytes().all(|byte| return byte.is_ascii_digit()));
}

/// When the game wrote the save, as the day (`yymmdd`) and the time (`hhmmss`)
/// at the end of its title. A header that fails its checksum tells nothing.
pub fn written_at(header: &[u8]) -> Option<(u64, u64)>
{
    let header = header.get(..HEADER_SIZE)?;
    let stored = header.get(TITLE_END..).and_then(|stored| return stored.try_into().ok()).map(u32::from_be_bytes)?;
    if title_checksum(header) != Some(stored)
    {
        return None;
    }
    let title = title_text(&title_units(header.get(TITLE_AT..TITLE_END)?));
    let (_, moment) = title.rsplit_once(" - ")?;
    let (day, time) = moment.split_once(' ')?;
    let [month, day, year] = numbers(day, '/')?;
    let [hour, minute, second] = numbers(time, ':')?;
    let is_moment = (1..=12).contains(&month) && (1..=31).contains(&day) && hour < 24 && minute < 60 && second < 60;
    return is_moment.then(|| return (joined([year, month, day]), joined([hour, minute, second])));
}

/// Three numbers of two digits.
fn numbers(text: &str, separator: char) -> Option<[u64; 3]>
{
    let mut parts = text.split(separator).map(|part| {
        let is_number = part.len() == 2 && part.bytes().all(|byte| return byte.is_ascii_digit());
        return is_number.then(|| return part.parse().ok()).flatten();
    });
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    return parts.next().is_none().then_some(numbers);
}

/// Three numbers of two digits as one, the first counting most.
fn joined(numbers: [u64; 3]) -> u64
{
    return numbers.into_iter().fold(0, |whole, number| return whole.saturating_mul(100).saturating_add(number));
}

fn title_units(title: &[u8]) -> Vec<u16>
{
    return title
        .chunks_exact(UNIT)
        .filter_map(|unit| return unit.try_into().ok().map(u16::from_le_bytes))
        .collect();
}

/// How many units the text has before the zeros that fill the field.
fn text_length(units: &[u16]) -> usize
{
    return units.iter().position(|unit| return *unit == 0).unwrap_or(units.len());
}

fn title_text(units: &[u16]) -> String
{
    return String::from_utf16_lossy(units.get(..text_length(units)).unwrap_or(&[]));
}

/// Put another percentage in the title. A title that carries none, or has no
/// room for a longer one, stays as it is: only the load menu shows it.
pub(crate) fn show_percentage(save: &mut [u8], percentage: f32)
{
    let Some(title) = save.get_mut(TITLE_AT..TITLE_END) else
    {
        return;
    };
    let units = title_units(title);
    let length = text_length(&units);
    let Some(changed) = with_percentage(&title_text(&units), percentage) else
    {
        return;
    };
    let mut changed: Vec<u16> = changed.encode_utf16().collect();
    if changed.len() >= units.len()
    {
        return;
    }
    // What the shorter title leaves over is cleared; the rest is not touched.
    changed.resize(changed.len().max(length), 0);
    for (slot, unit) in title.chunks_exact_mut(UNIT).zip(changed)
    {
        slot.copy_from_slice(&unit.to_le_bytes());
    }
}

/// The text with the number before its last `%)` replaced.
fn with_percentage(text: &str, percentage: f32) -> Option<String>
{
    let end = text.rfind("%)")?;
    let (before, after) = text.split_at_checked(end)?;
    let start = before.rfind('(')?.checked_add(1)?;
    let (before, number) = before.split_at_checked(start)?;
    let is_number = number.chars().all(|digit| return digit.is_ascii_digit() || matches!(digit, '.' | ','));
    if number.is_empty() || !is_number
    {
        return None;
    }
    let mut shown = format!("{percentage:.1}");
    if number.contains(',')
    {
        shown = shown.replace('.', ",");
    }
    return Some(format!("{before}{shown}{after}"));
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::HEADER_SIZE;

    fn header(text: &str) -> Vec<u8>
    {
        let mut header = vec![0u8; HEADER_SIZE];
        for (index, unit) in text.encode_utf16().enumerate()
        {
            header[TITLE_AT + index * UNIT..][..UNIT].copy_from_slice(&unit.to_le_bytes());
        }
        return header;
    }

    fn save(text: &str) -> Vec<u8>
    {
        let mut save = header(text);
        let checksum = title_checksum(&save).expect("title");
        save[TITLE_END..].copy_from_slice(&checksum.to_be_bytes());
        return save;
    }

    #[test]
    fn the_title_says_when_the_save_was_written()
    {
        let earlier = written_at(&save("(Autosave) A - B (9.9%) - 12/31/25 23:59:59"));
        let later = written_at(&save("A - B (9.9%) - 01/02/26 04:05:06"));
        assert_eq!(earlier, Some((251_231, 235_959)));
        assert_eq!(later, Some((260_102, 40_506)));
        assert!(later > earlier);
    }

    #[test]
    fn a_title_without_a_date_or_with_a_wrong_checksum_says_nothing()
    {
        for title in ["", "A (9.9%)", "A - 13/02/26 04:05:06", "A - 01/02/26 24:05:06", "A - 1/2/26 4:05:06", "A - 01/02/26/03 04:05:06"]
        {
            assert_eq!(written_at(&save(title)), None, "{title}");
        }
        let mut damaged = save("A - 01/02/26 04:05:06");
        damaged[TITLE_AT] = b'B';
        assert_eq!(written_at(&damaged), None);
        assert_eq!(written_at(b"short"), None);
    }

    #[test]
    fn a_save_is_known_by_its_name()
    {
        assert!(is_save_name("SGTA50015") && is_save_name("sgta50000"));
        for name in ["SGTA50015.bak", "SGTA5001", "SGTA412", "SGTA5001x", "pc_settings.bin"]
        {
            assert!(!is_save_name(name), "{name}");
        }
    }

    #[test]
    fn the_title_shows_the_new_percentage_and_keeps_everything_else()
    {
        for (title, percentage, expected) in [
            ("Autosave) A (B) (9.9%) - 01/02/03 04:05:06", 10.04, "Autosave) A (B) (10.0%) - 01/02/03 04:05:06"),
            ("Slot (12,5%) x", 1.59, "Slot (1,6%) x"),
            ("No number (x%) here", 5.0, "No number (x%) here"),
            ("Nothing at all", 5.0, "Nothing at all"),
        ]
        {
            let mut save = header(title);
            show_percentage(&mut save, percentage);
            assert_eq!(save, header(expected), "{title}");
        }
    }
}
