//! How the words that are typed find a name, and which of its letters they are.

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
    for letter in text.chars()
    {
        match letter
        {
            '\'' | '\u{2019}' =>
            {}
            letter if letter.is_alphanumeric() => plain.extend(letter.to_lowercase()),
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
    let letters: Vec<char> = name.chars().map(|letter| return letter.to_lowercase().next().unwrap_or(letter)).collect();
    let mut found = vec![false; letters.len()];
    for word in search.split_whitespace()
    {
        let word: Vec<char> = word.chars().collect();
        let places = letters.windows(word.len()).enumerate().filter(|(_, part)| return *part == word.as_slice());
        let places: Vec<usize> = places.map(|(place, _)| return place).collect();
        let starts_a_word = |place: &&usize| {
            let before = place.checked_sub(1).and_then(|before| return letters.get(before));
            return before.is_none_or(|letter| return !letter.is_alphanumeric());
        };
        if let Some(place) = places.iter().find(starts_a_word).or(places.first())
        {
            found.iter_mut().skip(*place).take(word.len()).for_each(|is_found| *is_found = true);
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
    }
}
