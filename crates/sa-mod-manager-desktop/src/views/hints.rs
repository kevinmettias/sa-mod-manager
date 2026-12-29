//! The words of the hints, a file for each page. A page takes its hints from here, so
//! that all of them can be read one after the other, and checked together.
//!
//! How one is written: `what` says what the thing is and what happens when it is
//! used; `why` what that is good for; `when` names the moment in which somebody wants
//! it. Whole sentences in plain words, nothing twice, and no word that only the
//! program knows. The name is what stands on the thing.

use crate::state::UiTab;
use super::hint::Hint;

/// Hints by name, and `ALL` as a list of them.
macro_rules! hints
{
    ($($constant:ident = $name:literal { what: $what:literal, why: $why:literal, when: $when:literal $(, keys: $keys:literal)? $(,)? })*) =>
    {
        $(
            pub(crate) const $constant: crate::views::hint::Hint =
                crate::views::hint::Hint { name: $name, what: $what, why: $why, when: $when, keys: concat!($($keys)?) };
        )*
        pub(super) const ALL: &[(&str, crate::views::hint::Hint)] = &[$((stringify!($constant), $constant)),*];
    };
}

pub(super) mod bytes;
pub(super) mod completion;
pub(super) mod content;
pub(super) mod games;
pub(super) mod health;
pub(super) mod import;
pub(super) mod launch;
pub(super) mod folder_loader;
pub(super) mod map;
pub(super) mod map_lists;
pub(super) mod marker_card;
pub(super) mod memory;
pub(super) mod mods;
pub(super) mod overview;
pub(super) mod profiles;
pub(super) mod save_editor;
pub(super) mod saves;
pub(super) mod steam;
pub(super) mod story;
pub(super) mod telemetry;
pub(super) mod venues;
pub(crate) mod window;

/// The hints of one file, by the names of their constants.
type OfPage = &'static [(&'static str, Hint)];

/// Every file of hints with the page that it is about. What stands on every page is
/// told of with the first one.
const PAGES: &[(UiTab, OfPage)] = &[
    (UiTab::Bytes, bytes::ALL),
    (UiTab::Completion, completion::ALL),
    (UiTab::Content, content::ALL),
    (UiTab::Game, games::ALL),
    (UiTab::Health, health::ALL),
    (UiTab::Import, import::ALL),
    (UiTab::Run, launch::ALL),
    (UiTab::Loader, folder_loader::ALL),
    (UiTab::Map, map::ALL),
    (UiTab::Map, map_lists::ALL),
    (UiTab::Map, marker_card::ALL),
    (UiTab::Memory, memory::ALL),
    (UiTab::Mods, mods::ALL),
    (UiTab::Home, overview::ALL),
    (UiTab::Mods, profiles::ALL),
    (UiTab::Saves, save_editor::ALL),
    (UiTab::Saves, saves::ALL),
    (UiTab::Steam, steam::ALL),
    (UiTab::Completion, story::ALL),
    (UiTab::Telemetry, telemetry::ALL),
    (UiTab::Map, venues::ALL),
    (UiTab::Home, window::ALL),
];

/// All hints, each with the page that has what it explains.
pub(super) fn with_their_pages() -> impl Iterator<Item = (UiTab, &'static Hint)>
{
    return PAGES.iter().flat_map(|(tab, hints)| return hints.iter().map(|(_, hint)| return (*tab, hint)));
}

#[cfg(test)]
mod tests
{
    use super::super::hint::Hint;

    /// So much is read in the moment a pointer rests.
    const LONGEST_WHAT: usize = 300;
    const LONGEST_REASON: usize = 190;

    fn all() -> Vec<(&'static str, Hint)>
    {
        return super::PAGES.iter().flat_map(|(_, hints)| return hints.iter().copied()).collect();
    }

    /// Every source file of the window but those with the words.
    fn sources(folder: &std::path::Path, texts: &mut String)
    {
        for entry in std::fs::read_dir(folder).expect("the folder of the sources").flatten()
        {
            let path = entry.path();
            if path.is_dir() && !path.ends_with("hints")
            {
                sources(&path, texts);
            }
            else if path.is_file() && !path.ends_with("hints.rs")
            {
                texts.push_str(&std::fs::read_to_string(&path).expect("a source file"));
            }
        }
    }

    #[test]
    fn every_hint_is_said_somewhere()
    {
        let mut texts = String::new();
        sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut texts);
        let is_word = |character: char| return character.is_alphanumeric() || character == '_';
        let words: std::collections::BTreeSet<&str> = texts.split(|character| return !is_word(character)).collect();
        let unused: Vec<&str> = all().into_iter().map(|(constant, _)| return constant).filter(|constant| return !words.contains(constant)).collect();
        assert!(unused.is_empty(), "nothing is explained with {unused:?}");
    }

    #[test]
    fn every_hint_says_what_it_is_why_and_when_in_whole_sentences()
    {
        let mut wrong = Vec::new();
        for (constant, hint) in all()
        {
            let parts = [("what", hint.what, LONGEST_WHAT), ("why", hint.why, LONGEST_REASON), ("when", hint.when, LONGEST_REASON)];
            for (part, words, longest) in parts
            {
                let begins = words.chars().next().is_some_and(|first| return first.is_uppercase() || first.is_numeric() || first == '\u{201c}');
                if !begins || !words.ends_with(['.', '\u{201d}']) || words.len() > longest || words.contains("  ") || words.trim() != words
                {
                    wrong.push(format!("{constant}.{part} ({} of {longest}): {words}", words.len()));
                }
            }
            if hint.name.trim().is_empty() || hint.name.ends_with('.') || hint.what == hint.why || hint.why == hint.when
            {
                wrong.push(format!("{constant}: {}", hint.name));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn no_two_things_are_explained_with_the_same_words()
    {
        let mut seen = std::collections::BTreeMap::new();
        for (constant, hint) in all()
        {
            if let Some(other) = seen.insert(hint.what, constant)
            {
                panic!("{constant} says the same as {other}: {}", hint.what);
            }
        }
    }
}
