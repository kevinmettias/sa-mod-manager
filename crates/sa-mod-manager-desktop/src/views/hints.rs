//! The words of the hints, a file for each page. A page takes its hints from here, so
//! that all of them can be read one after the other, and checked together.
//!
//! How one is written: `what` says what the thing is and what happens when it is
//! used; `why` what that is good for; `when` names the moment in which somebody wants
//! it. Whole sentences in plain words, nothing twice, and no word that only the
//! program knows. The name is what stands on the thing.

/// Hints by name. In a test, `ALL` is a list of them.
macro_rules! hints
{
    ($($constant:ident = $name:literal { what: $what:literal, why: $why:literal, when: $when:literal $(, keys: $keys:literal)? $(,)? })*) =>
    {
        $(
            pub(in crate::views) const $constant: crate::views::hint::Hint =
                crate::views::hint::Hint { name: $name, what: $what, why: $why, when: $when, keys: concat!($($keys)?) };
        )*
        #[cfg(test)]
        pub(super) const ALL: &[(&str, crate::views::hint::Hint)] = &[$((stringify!($constant), $constant)),*];
    };
}

pub(super) mod completion;
pub(super) mod content;
pub(super) mod health;
pub(super) mod import;
pub(super) mod launch;
pub(super) mod loader;
pub(super) mod map;
pub(super) mod map_lists;
pub(super) mod marker_card;
pub(super) mod mods;
pub(super) mod overview;
pub(super) mod profiles;
pub(super) mod save_editor;
pub(super) mod saves;
pub(super) mod steam;
pub(super) mod story;
pub(super) mod window;

#[cfg(test)]
mod tests
{
    use super::super::hint::Hint;

    /// So much is read in the moment a pointer rests.
    const LONGEST_WHAT: usize = 300;
    const LONGEST_REASON: usize = 190;

    fn all() -> Vec<(&'static str, Hint)>
    {
        let pages: &[&[(&str, Hint)]] = &[
            super::completion::ALL,
            super::content::ALL,
            super::health::ALL,
            super::import::ALL,
            super::launch::ALL,
            super::loader::ALL,
            super::map::ALL,
            super::map_lists::ALL,
            super::marker_card::ALL,
            super::mods::ALL,
            super::overview::ALL,
            super::profiles::ALL,
            super::save_editor::ALL,
            super::saves::ALL,
            super::steam::ALL,
            super::story::ALL,
            super::window::ALL,
        ];
        return pages.iter().flat_map(|page| return page.iter().copied()).collect();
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
