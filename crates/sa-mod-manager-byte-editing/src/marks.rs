//! Words that a file has at the beginning of each of its parts, such as `BLOCK` in a save of GTA San Andreas.
//!
//! In the next save a part can be longer, and everything behind it stands elsewhere. Counted from the mark before it, a
//! place is the same in both.

use std::collections::HashMap;

/// A mark has so many letters, or more.
const SHORTEST: usize = 4;
const LONGEST: usize = 16;
/// It stands before each part, and a file has at least so many of them.
const FEWEST: usize = 4;

/// The marks of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marks
{
    pub word: String,
    /// Where each of them begins, in ascending order.
    pub places: Vec<u64>,
}

/// A place as it is counted from the mark before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FromMark
{
    /// Which of the marks, where 0 is the first.
    pub number: usize,
    /// How far behind the end of the mark.
    pub plus: u64,
}

impl Marks
{
    /// The word that divides these bytes into parts. Nothing when there is none.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Option<Self>
    {
        let mut counts: HashMap<&[u8], usize> = HashMap::new();
        for letters in bytes.split(|byte| return !byte.is_ascii_uppercase() && *byte != b'_')
        {
            // What comes next can begin with a letter, or be the next mark when a part is empty. So every beginning of
            // the letters may be the word.
            for word in (SHORTEST..=LONGEST).map_while(|length| return letters.get(..length))
            {
                let count = counts.entry(word).or_default();
                *count = count.saturating_add(1);
            }
        }
        let mut words: Vec<(&[u8], usize)> = counts.into_iter().filter(|(_, count)| return *count >= FEWEST).collect();
        // The most frequent, and of a word and its beginning, which is there as often, the word.
        words.sort_by(|(one, count), (other, other_count)| return (other_count, other.len()).cmp(&(count, one.len())).then_with(|| return one.cmp(other)));
        return words.into_iter().find_map(|(word, _)| {
            let places: Vec<u64> = places_of(bytes, word);
            // It divides the file as a whole. A name that comes again and again does so in one part.
            let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            let is_everywhere = places.first()?.saturating_mul(10) <= length && places.last()?.saturating_mul(2) >= length;
            return is_everywhere.then(|| return Self { word: String::from_utf8_lossy(word).into_owned(), places });
        });
    }

    /// The place counted from the last mark before it.
    #[must_use]
    pub fn from_mark(&self, at: u64) -> Option<FromMark>
    {
        let length = u64::try_from(self.word.len()).unwrap_or(0);
        let number = self.places.partition_point(|place| return place.saturating_add(length) <= at).checked_sub(1)?;
        return Some(FromMark { number, plus: at.saturating_sub(self.places.get(number)?.saturating_add(length)) });
    }
}

fn places_of(bytes: &[u8], word: &[u8]) -> Vec<u64>
{
    let found = bytes.windows(word.len().max(1)).enumerate().filter(|(_, part)| return *part == word);
    return found.filter_map(|(at, _)| return u64::try_from(at).ok()).collect();
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    fn save(lengths: &[usize]) -> Vec<u8>
    {
        return lengths.iter().flat_map(|length| return [b"BLOCK".to_vec(), vec![b'A'; usize::from(*length > 3)], vec![1; *length]].concat()).collect();
    }

    #[test]
    fn the_word_before_each_part_is_the_mark()
    {
        let bytes = save(&[20, 0, 3, 50, 9]);
        let marks = Marks::of(&bytes).expect("marks");
        assert_eq!((marks.word.as_str(), marks.places.as_slice()), ("BLOCK", [0, 26, 31, 39, 95].as_slice()));
        assert_eq!(marks.from_mark(50), Some(FromMark { number: 3, plus: 6 }));
        assert_eq!(marks.from_mark(5), Some(FromMark { number: 0, plus: 0 }));
        assert_eq!(marks.from_mark(3), None, "it is in the first mark itself");
        assert_eq!(marks.from_mark(28).map(|from| return from.number), Some(0), "in the second one it still belongs to the first");
    }

    #[test]
    fn a_name_that_comes_again_in_one_part_is_none()
    {
        let mut bytes = vec![0; 3000];
        for index in 0..20
        {
            bytes.splice(100 + index * 12..100 + index * 12 + 6, *b"UNUSED");
        }
        assert_eq!(Marks::of(&bytes), None);
        assert_eq!(Marks::of(&save(&[9, 9])), None, "two are too few");
        assert_eq!(Marks::of(&[]), None);
    }
}
