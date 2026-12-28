//! What is done to every byte of a stretch at once: filling it, turning it round, and
//! the sums and shifts with which simple files hide what they hold.

use crate::values::{Endian, Number, NumberKind};

/// One such change.
#[derive(Clone, Debug, PartialEq)]
pub enum Transform
{
    /// These bytes again and again.
    Fill(Vec<u8>),
    /// Exclusive or with these bytes, again and again.
    Xor(Vec<u8>),
    And(Vec<u8>),
    Or(Vec<u8>),
    Not,
    /// Add to every number of this kind. What is too large for it goes round.
    Add { kind: NumberKind, endian: Endian, by: f64 },
    Multiply { kind: NumberKind, endian: Endian, by: f64 },
    /// Turn the bits of every byte this many places to the left, and those that fall out come back in.
    RotateLeft(u32),
    /// Turn every group of this many bytes round: 2 and 4 change which end is first.
    SwapGroups(usize),
    Reverse,
}

/// `bytes` after the change. A stretch keeps its length.
///
/// # Errors
/// When the change needs bytes and has none, or the stretch is no whole number of what it works on.
pub fn transformed(bytes: &[u8], transform: &Transform) -> Result<Vec<u8>, String>
{
    let with = |key: &[u8], change: fn(u8, u8) -> u8| {
        if key.is_empty()
        {
            return Err("there are no bytes to do that with".to_string());
        }
        return Ok(bytes.iter().zip(key.iter().cycle()).map(|(byte, key)| return change(*byte, *key)).collect());
    };
    return match transform
    {
        Transform::Fill(key) => with(key, |_, key| return key),
        Transform::Xor(key) => with(key, |byte, key| return byte ^ key),
        Transform::And(key) => with(key, |byte, key| return byte & key),
        Transform::Or(key) => with(key, |byte, key| return byte | key),
        Transform::Not => Ok(bytes.iter().map(|byte| return !byte).collect()),
        Transform::Add { kind, endian, by } => each_number(bytes, *kind, *endian, |number| return number + by),
        Transform::Multiply { kind, endian, by } => each_number(bytes, *kind, *endian, |number| return number * by),
        Transform::RotateLeft(places) => Ok(bytes.iter().map(|byte| return byte.rotate_left(places % 8)).collect()),
        Transform::SwapGroups(length) => {
            whole_groups(bytes, *length)?;
            Ok(bytes.chunks(*length).flat_map(|group| return group.iter().rev().copied()).collect())
        }
        Transform::Reverse => Ok(bytes.iter().rev().copied().collect()),
    };
}

fn whole_groups(bytes: &[u8], length: usize) -> Result<(), String>
{
    return match bytes.len().checked_rem(length)
    {
        Some(0) => Ok(()),
        Some(over) => Err(format!("{over} bytes are left over when these {} are taken {length} at a time", bytes.len())),
        None => Err("a group needs at least one byte".to_string()),
    };
}

fn each_number(bytes: &[u8], kind: NumberKind, endian: Endian, change: impl Fn(f64) -> f64) -> Result<Vec<u8>, String>
{
    whole_groups(bytes, kind.length())?;
    let mut changed = Vec::with_capacity(bytes.len());
    for group in bytes.chunks(kind.length())
    {
        let number = kind.decode(group, endian).ok_or("a number is cut short")?;
        let result = change(number.as_f64());
        let number = match kind.limits()
        {
            None => Number::Double(result),
            Some((least, most)) => {
                let count = most.saturating_sub(least).saturating_add(1);
                #[expect(clippy::cast_possible_truncation, reason = "far below what an i128 holds, or stops at its end")]
                let whole = result.round() as i128;
                let into = whole.saturating_sub(least).checked_rem_euclid(count).unwrap_or(0);
                Number::Whole(into.saturating_add(least))
            }
        };
        changed.extend(kind.encode(number, endian)?);
    }
    return Ok(changed);
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    #[test]
    fn a_stretch_is_changed_as_a_whole()
    {
        let bytes = [0x01, 0x02, 0x03, 0x84];
        let cases = [
            (Transform::Fill(vec![0xAA, 0xBB, 0xCC]), [0xAA, 0xBB, 0xCC, 0xAA]),
            (Transform::Xor(vec![0xFF]), [0xFE, 0xFD, 0xFC, 0x7B]),
            (Transform::And(vec![0x0F]), [0x01, 0x02, 0x03, 0x04]),
            (Transform::Or(vec![0x10]), [0x11, 0x12, 0x13, 0x94]),
            (Transform::Not, [0xFE, 0xFD, 0xFC, 0x7B]),
            (Transform::Add { kind: NumberKind::U8, endian: Endian::Little, by: 127.0 }, [0x80, 0x81, 0x82, 0x03]),
            (Transform::Multiply { kind: NumberKind::U16, endian: Endian::Big, by: 2.0 }, [0x02, 0x04, 0x07, 0x08]),
            (Transform::RotateLeft(1), [0x02, 0x04, 0x06, 0x09]),
            (Transform::SwapGroups(2), [0x02, 0x01, 0x84, 0x03]),
            (Transform::Reverse, [0x84, 0x03, 0x02, 0x01]),
        ];
        for (transform, expected) in cases
        {
            assert_eq!(transformed(&bytes, &transform).as_deref(), Ok(expected.as_slice()), "{transform:?}");
        }
    }

    #[test]
    fn what_does_not_come_out_even_is_refused()
    {
        assert!(transformed(&[1, 2, 3], &Transform::SwapGroups(2)).expect_err("odd").contains("left over"));
        assert!(transformed(&[1, 2, 3], &Transform::SwapGroups(0)).is_err());
        assert!(transformed(&[1], &Transform::Xor(Vec::new())).is_err());
        let half = Transform::Add { kind: NumberKind::F32, endian: Endian::Little, by: 0.5 };
        assert_eq!(transformed(&1.0_f32.to_le_bytes(), &half), Ok(1.5_f32.to_le_bytes().to_vec()));
        assert!(transformed(&[1, 2], &half).is_err());
    }
}
