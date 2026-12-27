//! What is said about a mod in one line, the same wherever it is listed: who
//! made it, which version it is, and what it does.

use crate::prelude::EffectiveDisplay;

/// What stands between two things that are told in one line.
const BETWEEN: &str = "  \u{b7}  ";

/// The first line of `text` that says something.
fn first_line(text: &str) -> Option<&str>
{
    return text.lines().map(str::trim).find(|line| return !line.is_empty());
}

/// The version as it is read, `v2.4` for `2.4`; nothing where the name of the
/// mod ends in it already.
fn version_beside(title: &str, version: &str) -> Option<String>
{
    let version = first_line(version)?.replace('_', " ");
    let is_number = |text: &str| return text.starts_with(|sign: char| return sign.is_ascii_digit());
    let number = version.strip_prefix(['v', 'V']).filter(|rest| return is_number(rest)).unwrap_or(&version);
    let is_told = title.split([' ', '(', ')', '-', '_']).any(|word| return word.strip_prefix(['v', 'V']).unwrap_or(word) == number);
    if is_told
    {
        return None;
    }
    return Some(if is_number(number) { format!("v{number}") } else { version });
}

/// Who made the mod, its version, and what it is. What nobody described says
/// `otherwise` in the place of that.
pub(super) fn about_mod(display: &EffectiveDisplay, otherwise: Option<String>) -> Option<String>
{
    let author = display.author.as_deref().and_then(first_line).map(str::to_string);
    let version = display.version.as_deref().and_then(|version| return version_beside(&display.title, version));
    // A summary that starts as the name does says nothing new.
    let title = display.title.trim_end_matches(['.', '\u{2026}']);
    let summary = display.summary.as_deref().and_then(first_line).filter(|summary| return title.is_empty() || !summary.starts_with(title));
    let told = [author, version, summary.map(str::to_string).or(otherwise)];
    let told: Vec<String> = told.into_iter().flatten().collect();
    return (!told.is_empty()).then(|| return told.join(BETWEEN));
}

/// What an import brought: where its files go, and how much was in its archive.
pub(crate) fn import_in_words(places: usize, entries: usize) -> String
{
    let held = if entries == 1 { "1 entry".to_string() } else { format!("{entries} entries") };
    return format!("{} \u{b7} {held} in the archive", places_in_words(places));
}

/// To how many places in the game the files of a mod go.
pub(super) fn places_in_words(count: usize) -> String
{
    return match count
    {
        0 => "It is not known where its files go".to_string(),
        1 => "Its files go to one place".to_string(),
        count => format!("Its files go to {count} places"),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn display(title: &str, version: &str, summary: &str) -> EffectiveDisplay
    {
        return EffectiveDisplay {
            title: title.to_string(),
            author: Some("Mara".to_string()),
            version: Some(version.to_string()),
            summary: Some(summary.to_string()),
            ..EffectiveDisplay::default()
        };
    }

    #[test]
    fn a_line_tells_who_made_the_mod_and_what_it_is()
    {
        let told = about_mod(&display("Wet Roads", "1.2", "\nRain that stays.\nAnd more."), None);
        assert_eq!(told.as_deref(), Some("Mara  \u{b7}  v1.2  \u{b7}  Rain that stays."));
        assert_eq!(about_mod(&EffectiveDisplay::default(), None), None, "nothing is known, so nothing is said");
        assert_eq!(about_mod(&EffectiveDisplay::default(), Some(places_in_words(1))).as_deref(), Some("Its files go to one place"));
    }

    #[test]
    fn what_the_name_says_is_not_said_again()
    {
        let told = |title: &str, version: &str| return about_mod(&display(title, version, "Wet Roads."), None);
        assert_eq!(told("Wet Roads v1.2", "v1.2").as_deref(), Some("Mara  \u{b7}  Wet Roads."));
        assert_eq!(told("Wet Roads", "v1.2").as_deref(), Some("Mara  \u{b7}  v1.2"), "the summary is the name");
        assert_eq!(told("Wet Roads 1.25", "1.2").as_deref(), Some("Mara  \u{b7}  v1.2  \u{b7}  Wet Roads."), "another version is not this one");
    }

    #[test]
    fn a_version_is_written_one_way()
    {
        let written = |version: &str| return version_beside("Wet Roads", version);
        assert_eq!(["2.4", "v2.4", "V2.4"].map(written), ["v2.4", "v2.4", "v2.4"].map(|text| return Some(text.to_string())));
        assert_eq!(written("verified_2.5").as_deref(), Some("verified 2.5"));
        assert_eq!(written(" \n"), None);
    }
}
