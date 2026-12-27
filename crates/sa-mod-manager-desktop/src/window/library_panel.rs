//! What the Library page remembers: the search, which mods it shows, and every
//! imported mod by its name.

use super::ManagerWindow;
use crate::prelude::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long the names are kept before they are worked out again. A name can
/// come from a file, a source or the user, so it changes in many places.
const KEPT: Duration = Duration::from_millis(500);

/// Which of the imported mods the page shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LibrarySide
{
    #[default]
    All,
    InProfile,
    Outside,
}

/// One imported mod, as the page lists it.
pub(crate) struct LibraryEntry
{
    pub(crate) id: String,
    pub(crate) display: EffectiveDisplay,
    /// Everything the search looks at, in small letters.
    words: String,
}

impl LibraryEntry
{
    pub(crate) fn new(id: String, display: EffectiveDisplay) -> Self
    {
        let told = [Some(&display.title), display.author.as_ref(), display.summary.as_ref(), Some(&id)];
        let words = told.into_iter().flatten().map(|text| return text.to_lowercase()).collect::<Vec<_>>().join("\n");
        return Self { id, display, words };
    }

    /// Whether every word of `search`, in small letters, is found.
    pub(crate) fn matches(&self, search: &str) -> bool
    {
        return search.split_whitespace().all(|word| return self.words.contains(word));
    }
}

#[derive(Default)]
pub(crate) struct LibraryPanelState
{
    pub(crate) search: String,
    pub(crate) side: LibrarySide,
    entries: Arc<Vec<LibraryEntry>>,
    read_at: Option<Instant>,
}

impl ManagerWindow
{
    /// Every imported mod, in the order of the names.
    pub(crate) fn library_entries(&mut self) -> Arc<Vec<LibraryEntry>>
    {
        let is_fresh = self.library.read_at.is_some_and(|read_at| return read_at.elapsed() < KEPT);
        if !is_fresh || self.library.entries.len() != self.state.mods.len()
        {
            let mods = self.state.mods.iter().map(|item| return &item.config.id);
            let entries = mods.map(|id| return LibraryEntry::new(id.clone(), self.mod_display(id))).collect();
            self.library.entries = Arc::new(by_name(entries));
            self.library.read_at = Some(Instant::now());
        }
        return Arc::clone(&self.library.entries);
    }
}

fn by_name(mut entries: Vec<LibraryEntry>) -> Vec<LibraryEntry>
{
    entries.sort_by_cached_key(|entry| return (entry.display.title.to_lowercase(), entry.id.clone()));
    return entries;
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn entry(id: &str, title: &str, author: Option<&str>) -> LibraryEntry
    {
        let display = EffectiveDisplay { title: title.to_string(), author: author.map(str::to_string), ..EffectiveDisplay::default() };
        return LibraryEntry::new(id.to_string(), display);
    }

    #[test]
    fn a_mod_is_found_by_any_words_of_its_name_or_author()
    {
        let mod_entry = entry("1490_roads", "Wet Roads", Some("Mara"));
        for search in ["", "roads wet", "mara", "1490", "road ma"]
        {
            assert!(mod_entry.matches(search), "{search:?}");
        }
        assert!(!mod_entry.matches("wet cars"));
    }

    #[test]
    fn the_library_goes_by_name_and_not_by_the_number_in_the_id()
    {
        let entries = by_name(vec![entry("1", "tyres", None), entry("2", "Roads", None), entry("3", "Cars", None)]);
        let names: Vec<&str> = entries.iter().map(|entry| return entry.display.title.as_str()).collect();
        assert_eq!(names, ["Cars", "Roads", "tyres"]);
    }
}
