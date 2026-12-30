//! The part of the address that nobody can guess.

use std::io;

/// No letter or digit that looks like another one: the address is typed by hand now and then.
const LETTERS: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";

/// So many of them can have as many values as a number of 59 bits.
const LENGTH: usize = 12;

/// Twelve random letters and digits.
pub(crate) fn new_key() -> io::Result<String>
{
    let mut key = String::with_capacity(LENGTH);
    while key.len() < LENGTH
    {
        let mut bytes = [0_u8; 32];
        getrandom::fill(&mut bytes).map_err(|err| return io::Error::other(err.to_string()))?;
        let rest = LENGTH.saturating_sub(key.len());
        key.extend(bytes.into_iter().filter_map(letter).take(rest));
    }
    return Ok(key);
}

/// Every letter comes out of as many bytes as every other one. The bytes that are left over
/// then give none.
fn letter(byte: u8) -> Option<char>
{
    let place = usize::from(byte);
    let fair = usize::from(u8::MAX).checked_div(LETTERS.len())?.checked_mul(LETTERS.len())?;
    if place >= fair
    {
        return None;
    }
    return LETTERS.get(place.checked_rem(LETTERS.len())?).map(|letter| return char::from(*letter));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_key_is_long_and_never_the_same()
    {
        let keys = [new_key().expect("a key"), new_key().expect("a key")];
        assert!(keys.iter().all(|key| return key.len() == LENGTH && key.bytes().all(|letter| return LETTERS.contains(&letter))));
        assert_ne!(keys[0], keys[1]);
    }

    #[test]
    fn no_letter_comes_more_often_than_another()
    {
        let mut counts = std::collections::BTreeMap::new();
        for letter in (0..=u8::MAX).filter_map(letter)
        {
            *counts.entry(letter).or_insert(0_usize) += 1;
        }
        assert_eq!(counts.len(), LETTERS.len());
        assert!(counts.values().all(|count| return *count == 8));
    }
}
