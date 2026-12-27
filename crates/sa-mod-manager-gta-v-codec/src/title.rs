//! The title in the plaintext header, which carries the completion percentage
//! as text: `... (50.8%) - 03/12/26 23:37:34`.

use crate::TITLE_END;

const TITLE_AT: usize = 4;
const UNIT: usize = 2;

/// Put another percentage in the title. A title that carries none, or has no
/// room for a longer one, stays as it is: only the load menu shows it.
pub(crate) fn show_percentage(save: &mut [u8], percentage: f32)
{
    let Some(title) = save.get_mut(TITLE_AT..TITLE_END) else
    {
        return;
    };
    let units: Vec<u16> = title
        .chunks_exact(UNIT)
        .filter_map(|unit| return unit.try_into().ok().map(u16::from_le_bytes))
        .collect();
    let length = units.iter().position(|unit| return *unit == 0).unwrap_or(units.len());
    let text = String::from_utf16_lossy(units.get(..length).unwrap_or(&[]));
    let Some(changed) = with_percentage(&text, percentage) else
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
