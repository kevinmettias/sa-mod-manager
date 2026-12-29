//! Texts of games that have a character set of their own. A table says which bytes stand for which letters, one
//! line for each: `41=A`, `8440=the`. And where nobody has a table, a text that is known to be there tells one.

use crate::search::{BytePattern, Query, SearchOptions, find_all};
use crate::source::ByteSource;
use crate::values::hex;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::ops::Range;

const LONGEST_KEY: usize = 8;
/// More lines than this are no table.
const MOST_LINES: usize = 100_000;

/// Which bytes stand for which text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextTable
{
    texts: HashMap<Vec<u8>, String>,
    /// The other way round, for what is typed.
    bytes: HashMap<String, Vec<u8>>,
    longest_key: usize,
    longest_text: usize,
}

fn bytes_of(digits: &str) -> Option<Vec<u8>>
{
    let is_whole = !digits.is_empty() && digits.len().is_multiple_of(2) && digits.is_ascii();
    let pairs = digits.as_bytes().chunks(2).map(|pair| return u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok());
    return pairs.collect::<Option<Vec<u8>>>().filter(|bytes| return is_whole && bytes.len() <= LONGEST_KEY);
}

impl TextTable
{
    /// Read a table: `41=A` on each line. `*0A` is the end of a line and `/00` the end of a text, as in the
    /// tables that people share. An empty line and one that begins with `#` or `;` says nothing.
    ///
    /// # Errors
    /// Which line cannot be read.
    pub fn parse(text: &str) -> Result<Self, String>
    {
        let mut table = Self::default();
        for (index, line) in text.trim_start_matches('\u{feff}').lines().enumerate()
        {
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() || line.starts_with(['#', ';', '@'])
            {
                continue;
            }
            let faulty = || return format!("line {} is none of a text table: `{}`; one reads like 41=A", index.saturating_add(1), line.chars().take(40).collect::<String>());
            let (digits, letters) = match line.chars().next()
            {
                Some('*') => (line.get(1..).unwrap_or_default().split('=').next().unwrap_or_default(), "\n"),
                Some('/') => (line.get(1..).unwrap_or_default().split('=').next().unwrap_or_default(), "\u{2205}"),
                _ => line.split_once('=').ok_or_else(faulty)?,
            };
            table.add(bytes_of(digits.trim()).ok_or_else(faulty)?, letters);
            if table.texts.len() > MOST_LINES
            {
                return Err(format!("the table has more than {MOST_LINES} lines"));
            }
        }
        return if table.texts.is_empty() { Err("the table has no line like 41=A".to_string()) } else { Ok(table) };
    }

    fn add(&mut self, bytes: Vec<u8>, text: &str)
    {
        if text.is_empty()
        {
            return;
        }
        self.longest_key = self.longest_key.max(bytes.len());
        self.longest_text = self.longest_text.max(text.chars().count());
        // Of several bytes for one text the first is what is written.
        self.bytes.entry(text.to_string()).or_insert_with(|| return bytes.clone());
        self.texts.insert(bytes, text.to_string());
    }

    /// The table as it is written down, in the order of the bytes.
    #[must_use]
    pub fn written(&self) -> String
    {
        let ordered: BTreeMap<&Vec<u8>, &String> = self.texts.iter().collect();
        let mut text = String::new();
        for (bytes, letters) in ordered
        {
            let digits: String = hex(bytes).split_whitespace().collect();
            let _ = match letters.as_str()
            {
                "\n" => writeln!(text, "*{digits}"),
                "\u{2205}" => writeln!(text, "/{digits}"),
                letters => writeln!(text, "{digits}={letters}"),
            };
        }
        return text;
    }

    /// The longest entry that `bytes` begin with, and how many bytes it takes.
    fn first_of(&self, bytes: &[u8]) -> Option<(usize, &str)>
    {
        return (1..=self.longest_key.min(bytes.len())).rev().find_map(|length| {
            return self.texts.get(bytes.get(..length)?).map(|text| return (length, text.as_str()));
        });
    }

    /// The text that begins at each byte. A byte that belongs to the one before it has an empty text, and one
    /// that stands for nothing has none.
    #[must_use]
    pub fn cells(&self, bytes: &[u8]) -> Vec<Option<&str>>
    {
        let mut cells = Vec::with_capacity(bytes.len());
        while let Some(rest) = bytes.get(cells.len()..).filter(|rest| return !rest.is_empty())
        {
            match self.first_of(rest)
            {
                Some((length, text)) => {
                    cells.push(Some(text));
                    cells.extend((1..length).map(|_| return Some("")));
                }
                None => cells.push(None),
            }
        }
        return cells;
    }

    /// The bytes as a text. One that stands for nothing is written `{1F}`.
    #[must_use]
    pub fn decode(&self, bytes: &[u8]) -> String
    {
        let cells = self.cells(bytes).into_iter().zip(bytes);
        return cells.map(|(text, byte)| return text.map_or_else(|| return format!("{{{byte:02X}}}"), str::to_string)).collect();
    }

    /// A text as bytes, with `{1F}` for a byte that stands for nothing.
    ///
    /// # Errors
    /// Which letter the table does not have.
    pub fn encode(&self, text: &str) -> Result<Vec<u8>, String>
    {
        let mut bytes = Vec::new();
        let mut rest = text;
        while let Some(letter) = rest.chars().next()
        {
            let raw = rest.strip_prefix('{').and_then(|behind| return behind.split_once('}')).and_then(|(digits, behind)| return Some((bytes_of(digits)?, behind)));
            if let Some((own, behind)) = raw
            {
                bytes.extend(own);
                rest = behind;
                continue;
            }
            let ends: Vec<usize> = rest.char_indices().map(|(at, letter)| return at.saturating_add(letter.len_utf8())).take(self.longest_text).collect();
            let found = ends.into_iter().rev().find_map(|end| return Some((end, self.bytes.get(rest.get(..end)?)?)));
            let (end, own) = found.ok_or_else(|| return format!("the text table has nothing for `{letter}`"))?;
            bytes.extend(own);
            rest = rest.get(end..).unwrap_or_default();
        }
        return Ok(bytes);
    }

    /// The places where a text stands.
    ///
    /// # Errors
    /// Which letter the table does not have.
    pub fn query(&self, text: &str) -> Result<Query, String>
    {
        return self.encode(text).map(|bytes| return Query::Pattern(BytePattern::exact(&bytes)));
    }

    /// Every row of at least `shortest` letters that the table knows, with where it begins.
    #[must_use]
    pub fn texts(&self, source: &dyn ByteSource, range: Range<u64>, shortest: usize, limit: usize) -> Vec<(u64, String)>
    {
        const WINDOW: usize = 1 << 16;
        let mut found = Vec::new();
        let mut at = range.start;
        let (mut begin, mut text) = (at, String::new());
        while at < range.end && found.len() < limit
        {
            let length = usize::try_from(range.end.saturating_sub(at)).unwrap_or(usize::MAX).min(WINDOW.saturating_add(self.longest_key));
            let bytes = source.bytes_up_to(at, length);
            let mut used = 0_usize;
            while used < WINDOW.min(bytes.len())
            {
                let own = self.first_of(bytes.get(used..).unwrap_or_default());
                let place = at.saturating_add(u64::try_from(used).unwrap_or(0));
                match own.filter(|(_, letters)| return *letters != "\u{2205}")
                {
                    Some((taken, letters)) => {
                        begin = if text.is_empty() { place } else { begin };
                        text.push_str(letters);
                        used = used.saturating_add(taken);
                    }
                    None => {
                        used = used.saturating_add(own.map_or(1, |(taken, _)| return taken));
                        if text.chars().count() >= shortest
                        {
                            found.push((begin, text.clone()));
                        }
                        text.clear();
                    }
                }
            }
            if used == 0
            {
                break;
            }
            at = at.saturating_add(u64::try_from(used).unwrap_or(u64::MAX));
        }
        if text.chars().count() >= shortest
        {
            found.push((begin, text));
        }
        found.truncate(limit);
        return found;
    }
}

/// Where a known text may stand in letters that nobody knows, and the table that follows from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Guess
{
    pub at: u64,
    /// How many bytes each letter takes, one or two.
    pub width: usize,
    pub table: TextTable,
}

/// The alphabets that games keep in one piece: letters of one kind stand in their usual order.
const ALPHABETS: [(char, char); 3] = [('A', 'Z'), ('a', 'z'), ('0', '9')];
/// So many letters have to fit together, or chance does.
const LEAST_FITTING: usize = 4;

/// The letters of a text that stand in one alphabet, by their places in the text.
fn letters_of(text: &[char], alphabet: (char, char)) -> Vec<(usize, u8)>
{
    let own = text.iter().enumerate().filter(|(_, letter)| return (alphabet.0..=alphabet.1).contains(*letter));
    return own.filter_map(|(index, letter)| return Some((index, u8::try_from(u32::from(*letter)).ok()?))).collect();
}

/// Look for a text whose letters are as far from each other as in the usual alphabet, wherever that begins.
///
/// # Errors
/// When the text has too few different letters to be told from chance.
pub fn guess_table(source: &dyn ByteSource, range: Range<u64>, text: &str, limit: usize) -> Result<Vec<Guess>, String>
{
    let text: Vec<char> = text.chars().collect();
    let parts: Vec<((char, char), Vec<(usize, u8)>)> = ALPHABETS.into_iter().map(|alphabet| return (alphabet, letters_of(&text, alphabet))).filter(|(_, letters)| return !letters.is_empty()).collect();
    // Each letter after the first of its alphabet can fit or not, and the same one again tells little.
    let telling: usize = parts.iter().map(|(_, letters)| {
        let mut different: Vec<u8> = letters.iter().map(|(_, letter)| return *letter).collect();
        different.sort_unstable();
        different.dedup();
        return different.len().saturating_sub(1);
    }).sum();
    if telling < LEAST_FITTING
    {
        return Err(format!("a text with at least {} different letters of one kind is needed, as a shorter one stands everywhere by chance", LEAST_FITTING.saturating_add(1)));
    }
    const WINDOW: usize = 1 << 20;
    let mut found = Vec::new();
    for width in [1_usize, 2]
    {
        let length = text.len().saturating_mul(width);
        let mut at = range.start;
        while at < range.end && found.len() < limit
        {
            let bytes = source.bytes_up_to(at, usize::try_from(range.end.saturating_sub(at)).unwrap_or(usize::MAX).min(WINDOW.saturating_add(length)));
            for (index, own) in bytes.windows(length.max(1)).take(WINDOW).enumerate()
            {
                let byte = |place: usize| return own.get(place.saturating_mul(width)).copied().unwrap_or(0);
                let shifts: Option<Vec<((char, char), u8)>> = parts.iter().map(|(alphabet, letters)| {
                    let (first, letter) = *letters.first()?;
                    let shift = byte(first).wrapping_sub(letter);
                    return letters.iter().all(|(place, letter)| return byte(*place).wrapping_sub(*letter) == shift).then_some((*alphabet, shift));
                }).collect();
                // The other byte of a wide letter is the same for all of them.
                let second = own.get(1).copied().unwrap_or(0);
                let is_even = width == 1 || own.chunks_exact(2).all(|two| return two.get(1) == Some(&second));
                if let Some(shifts) = shifts.filter(|_| return is_even)
                {
                    let mut table = TextTable::default();
                    for ((from, to), shift) in shifts
                    {
                        for letter in from..=to
                        {
                            let low = u8::try_from(u32::from(letter)).unwrap_or(0).wrapping_add(shift);
                            table.add(if width == 1 { vec![low] } else { vec![low, second] }, &letter.to_string());
                        }
                    }
                    found.push(Guess { at: at.saturating_add(u64::try_from(index).unwrap_or(0)), width, table });
                    if found.len() >= limit
                    {
                        break;
                    }
                }
            }
            at = at.saturating_add(u64::try_from(WINDOW).unwrap_or(u64::MAX));
        }
    }
    return Ok(found);
}

/// The places of a text, for whoever searches with a table.
///
/// # Errors
/// Which letter the table does not have.
pub fn find_text(source: &dyn ByteSource, table: &TextTable, text: &str, limit: usize) -> Result<Vec<u64>, String>
{
    let query = table.query(text)?;
    let options = SearchOptions { limit, ..SearchOptions::default() };
    return Ok(find_all(source, 0..source.end(), &query, options).into_iter().map(|found| return found.at).collect());
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    fn table() -> TextTable
    {
        return TextTable::parse("# a game\n80=A\n81=B\n82=C\nF101=the\nF1=t\n00= \n*FE\n/FF\n").expect("a table");
    }

    #[test]
    fn the_longest_entry_stands_for_the_bytes()
    {
        let table = table();
        assert_eq!(table.decode(&[0x80, 0xF1, 1, 0, 0xF1, 0x82, 0xFE, 0x33]), "Athe tC\n{33}");
        assert_eq!(table.cells(&[0xF1, 1, 0x33]), [Some("the"), Some(""), None]);
        let bytes = table.encode("the A{33}tB").expect("bytes");
        assert_eq!(bytes, [0xF1, 1, 0, 0x80, 0x33, 0xF1, 0x81]);
        assert_eq!(table.decode(&bytes), "the A{33}tB");
        assert!(table.encode("xyz").expect_err("no such letter").contains("`x`"));
        assert_eq!(TextTable::parse(&table.written()), Ok(table));
    }

    #[test]
    fn a_line_that_is_none_is_named()
    {
        for (text, told) in [("80=A\nhello", "line 2"), ("8=A", "line 1"), ("ZZ=A", "line 1"), ("", "no line")]
        {
            assert!(TextTable::parse(text).expect_err(text).contains(told), "{text}");
        }
        assert!(TextTable::parse("3D==").is_ok_and(|table| return table.decode(&[0x3D]) == "="));
    }

    #[test]
    fn texts_are_found_and_listed_with_the_table()
    {
        let bytes: Vec<u8> = [&[1, 2, 3][..], &[0x80, 0x81, 0x82, 0xFF], &[0x82, 0x81, 0x80, 0, 0x80, 0xFF, 9]].concat();
        let table = table();
        assert_eq!(table.texts(&bytes, 0..14, 3, 10), [(3, "ABC".to_string()), (7, "CBA A".to_string())]);
        assert_eq!(find_text(&bytes, &table, "BA", 10), Ok(vec![8]));
    }

    #[test]
    fn a_known_text_tells_the_table()
    {
        // The small letters begin at 0x10, the large ones at 0x60.
        let hidden = |text: &str| -> Vec<u8> {
            return text.bytes().map(|letter| return match letter
            {
                b'a'..=b'z' => letter - b'a' + 0x10,
                b'A'..=b'Z' => letter - b'A' + 0x60,
                _ => 0xF0,
            }).collect();
        };
        let bytes = [vec![7; 100], hidden("Welcome to Liberty City"), vec![9; 50]].concat();
        let found = guess_table(&bytes, 0..bytes.end(), "Liberty City", 10).expect("a search");
        assert_eq!(found.iter().map(|guess| return (guess.at, guess.width)).collect::<Vec<_>>(), [(111, 1)]);
        assert_eq!(found[0].table.decode(&bytes[100..107]), "Welcome");

        let wide: Vec<u8> = hidden("Liberty City").into_iter().flat_map(|letter| return [letter, 0x80]).collect();
        let found = guess_table(&wide, 0..wide.end(), "Liberty City", 10).expect("a search");
        assert_eq!(found.iter().map(|guess| return (guess.at, guess.width)).collect::<Vec<_>>(), [(0, 2)]);
        assert_eq!(found[0].table.encode("City").expect("bytes")[..2], [0x62, 0x80]);
        assert!(guess_table(&bytes, 0..bytes.end(), "aaaa", 10).expect_err("it tells nothing").contains("different letters"));
    }
}
