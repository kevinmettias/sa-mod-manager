//! How the words that are typed find a name, and which of its letters they are.

use crate::capabilities::search_words::{compared_letters, plainly};

/// How well something fits, the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Fit
{
    /// It is what was typed.
    Whole,
    /// The name starts with it.
    Start,
    /// Every word starts a word of the name.
    Words,
    /// Every word is somewhere in the name.
    Within,
    /// Some of the words are only in what is said of it.
    Beside,
}

/// A text as it is compared: small letters, and one space for any other sign.
pub(super) fn plain(text: &str) -> String
{
    let mut plain = String::with_capacity(text.len());
    for letter in plainly(text).chars()
    {
        match letter
        {
            letter if letter.is_alphanumeric() => plain.push(letter),
            _ if plain.is_empty() || plain.ends_with(' ') =>
            {}
            _ => plain.push(' '),
        }
    }
    plain.truncate(plain.trim_end().len());
    return plain;
}

/// How `search`, which is plain already, fits a name and what is said of it.
pub(super) fn fit_of(search: &str, name: &str, beside: &str) -> Option<Fit>
{
    let name = plain(name);
    if name == search
    {
        return Some(Fit::Whole);
    }
    if name.starts_with(search)
    {
        return Some(Fit::Start);
    }
    let words = || return search.split(' ');
    let starts_in = |text: &str, word: &str| return text.split(' ').any(|own| return own.starts_with(word));
    if words().all(|word| return starts_in(&name, word))
    {
        return Some(Fit::Words);
    }
    if words().all(|word| return name.contains(word))
    {
        return Some(Fit::Within);
    }
    let beside = plain(beside);
    return words().all(|word| return name.contains(word) || starts_in(&beside, word)).then_some(Fit::Beside);
}

/// Which letters of a name the words of `search` found: the start of a word
/// before any other place.
pub(super) fn found_letters(search: &str, name: &str) -> Vec<bool>
{
    let (places, letters): (Vec<usize>, Vec<char>) = compared_letters(name).unzip();
    let mut found = vec![false; name.chars().count()];
    for word in search.split_whitespace()
    {
        let word: Vec<char> = word.chars().collect();
        let starts = letters.windows(word.len()).enumerate().filter(|(_, part)| return *part == word.as_slice());
        let starts: Vec<usize> = starts.map(|(start, _)| return start).collect();
        let starts_a_word = |place: &&usize| {
            let before = place.checked_sub(1).and_then(|before| return letters.get(before));
            return before.is_none_or(|letter| return !letter.is_alphanumeric());
        };
        let Some(start) = starts.iter().find(starts_a_word).or(starts.first()) else
        {
            continue;
        };
        let last = start.saturating_add(word.len()).saturating_sub(1);
        if let Some((first, last)) = places.get(*start).zip(places.get(last))
        {
            // A sign between them that nobody types is found with them.
            let is_among = |(place, _): (usize, char)| return (first..=last).contains(&&place);
            found.iter_mut().zip(name.char_indices().map(is_among)).for_each(|(is_found, is_among)| *is_found |= is_among);
        }
    }
    return found;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn signs_and_capitals_do_not_matter()
    {
        assert_eq!(plain("  8-Track (Fisher's  Lagoon) "), "8 track fishers lagoon");
        assert_eq!(plain("\u{2026}"), "");
        assert_eq!([plain("Internet café"), plain("AK-47, gold")], ["internet cafe", "ak47 gold"]);
    }

    #[test]
    fn a_name_fits_better_the_more_of_it_was_typed()
    {
        let fit = |search: &str| return fit_of(search, "Ocean Docks (stunt jump 9)", "Unique stunt jumps Los Santos");
        assert_eq!(fit("ocean docks stunt jump 9"), Some(Fit::Whole));
        assert_eq!(fit("ocean"), Some(Fit::Start));
        assert_eq!(fit("9 docks"), Some(Fit::Words));
        assert_eq!(fit("cean"), Some(Fit::Within));
        assert_eq!(fit("docks santos"), Some(Fit::Beside));
        assert_eq!(fit("docks fierro"), None);
        assert!(Fit::Start < Fit::Words && Fit::Within < Fit::Beside);
    }

    #[test]
    fn the_letters_that_were_found_are_known()
    {
        let shown = |search: &str, name: &str| {
            let found = found_letters(search, name);
            return name.chars().zip(found).map(|(letter, is_found)| return if is_found { letter } else { '.' }).collect::<String>();
        };
        assert_eq!(shown("st do", "Fast Dodo Stunt"), ".....Do...St...");
        assert_eq!(shown("ast", "Fast"), ".ast");
        assert_eq!(shown("none", "Fast"), "....");
        assert_eq!(shown("fishers", "At Fisher's Lagoon"), "...Fisher's.......");
        assert_eq!([shown("ak47", "Gold AK-47"), shown("cafe", "The café")], [".....AK-47", "....café"]);
    }
}
