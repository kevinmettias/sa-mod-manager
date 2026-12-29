//! How the lists of the window are searched: every word has to be found somewhere in what
//! is said of a thing, in whatever order and whatever case.

/// What somebody looks for, word by word and in small letters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchWords
{
    words: Vec<String>,
}

impl SearchWords
{
    #[must_use]
    pub fn new(search: &str) -> Self
    {
        let plain = plainly(search);
        // "ak-" on the way to "ak-47".
        let words = plain.split_whitespace().map(|word| return word.trim_end_matches('-')).filter(|word| return !word.is_empty());
        return Self { words: words.map(str::to_string).collect() };
    }

    #[must_use]
    pub fn is_empty(&self) -> bool
    {
        return self.words.is_empty();
    }

    pub fn iter(&self) -> impl Iterator<Item = &str>
    {
        return self.words.iter().map(String::as_str);
    }

    /// Whether every word is in this text.
    #[must_use]
    pub fn are_in(&self, text: &str) -> bool
    {
        return self.iter().all(|word| return has_word(text, word));
    }

    /// The words that none of these texts has, for what else is to be told of a thing.
    #[must_use]
    pub fn left_by(&self, texts: &[&str]) -> Self
    {
        let is_told = |word: &String| return texts.iter().any(|text| return has_word(text, word));
        return Self { words: self.words.iter().filter(|word| return !is_told(word)).cloned().collect() };
    }
}

/// Whether a sign of a text is one that nobody types for sure: `fishers` finds "Fisher's",
/// and `ak47` finds "AK-47".
fn is_left_out(sign: char, before: Option<char>, after: Option<char>) -> bool
{
    let is_in_a_model = || return before.is_some_and(char::is_alphabetic) && after.is_some_and(|after| return after.is_ascii_digit());
    return matches!(sign, '\'' | '\u{2019}') || (sign == '-' && is_in_a_model());
}

/// A small letter as it is typed on any keyboard: `cafe` finds "café".
fn without_accent(letter: char) -> char
{
    return match letter
    {
        'à'..='å' => 'a',
        'ç' => 'c',
        'è'..='ë' => 'e',
        'ì'..='ï' => 'i',
        'ñ' => 'n',
        'ò'..='ö' => 'o',
        'ù'..='ü' => 'u',
        'ý' | 'ÿ' => 'y',
        other => other,
    };
}

/// The letters of a text as they are compared, small and without what is left out, each
/// with the place where it stands.
pub fn compared_letters(text: &str) -> impl Iterator<Item = (usize, char)>
{
    let mut before = None;
    let letters = text.char_indices().filter(move |(place, letter)| {
        let after = || return text.get(place.saturating_add(letter.len_utf8())..).and_then(|rest| return rest.chars().next());
        let is_left_out = is_left_out(*letter, before, after());
        before = Some(*letter);
        return !is_left_out;
    });
    return letters.flat_map(|(place, letter)| return letter.to_lowercase().map(move |letter| return (place, without_accent(letter))));
}

/// A text as it is compared.
#[must_use]
pub fn plainly(text: &str) -> String
{
    return compared_letters(text).map(|(_, letter)| return letter).collect();
}

/// Whether a text has a word, which is given as [`plainly`] writes it. A number is found where one
/// begins: `3` finds "level 3" and "Tag 36", and not "Tag 13".
#[must_use]
pub fn has_word(text: &str, word: &str) -> bool
{
    let text = plainly(text);
    return text.match_indices(word).any(|(place, _)| return is_a_beginning(&text, place, word));
}

/// Whether what is found at this place of a text counts, which is not so within a number.
#[must_use]
pub fn is_a_beginning(text: &str, place: usize, word: &str) -> bool
{
    let is_digit = |letter: char| return letter.is_ascii_digit();
    return !word.starts_with(is_digit) || !text.get(..place).is_some_and(|before| return before.ends_with(is_digit));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn every_word_counts_in_whatever_order()
    {
        let words = SearchWords::new("  ganton TAG ");
        assert!(words.are_in("Tag 36 in Ganton") && !words.are_in("Tag 36 in Idlewood"));
        assert_eq!(words.left_by(&["Tag 36", "Gang tags"]), SearchWords::new("ganton"));
        assert!(words.left_by(&["Tag 36", "Ganton"]).is_empty());
        assert!(SearchWords::new("fishers").are_in("Fisher's Lagoon") && SearchWords::new("Fisher\u{2019}s").are_in("Fishers"));
        assert!(SearchWords::new(" ").is_empty() && SearchWords::new("").are_in("anything"));
    }

    #[test]
    fn a_name_is_found_without_its_accents_and_hyphens()
    {
        let found = |search: &str, text: &str| return SearchWords::new(search).are_in(text);
        assert!(found("internet cafe", "Internet café") && found("CAFÉ", "Internet cafe"));
        for search in ["ak47", "AK-47", "ak 47", "ak", "ak-", "47"]
        {
            assert!(found(search, "Ammo of the AK-47"), "{search}");
        }
        assert!(found("tec9", "Micro SMG and Tec-9") && found("m4", "M4") && !found("tec47", "Tec-9"));
        assert!(found("8-track", "8-Track") && found("drive by", "Drive-by") && !found("drivebys", "Drive-by"));
        assert_eq!(plainly("10-20 players, not -5"), "10-20 players, not -5", "a hyphen says something there");
    }

    #[test]
    fn a_number_is_found_where_it_begins()
    {
        let found = |search: &str, text: &str| return SearchWords::new(search).are_in(text);
        assert!(found("tag 3", "Tag 3") && found("tag 3", "Tag 36") && found("level 10", "Taxi, level 10"));
        assert!(!found("tag 3", "Tag 13") && !found("0", "Taxi, level 10"));
        assert!(found("50", "$1,500 for 50 tags") && found("mp5", "The MP5"));
    }
}
