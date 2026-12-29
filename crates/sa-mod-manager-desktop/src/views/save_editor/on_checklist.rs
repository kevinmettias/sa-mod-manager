//! What the search on the editor's main page finds on the checklist. Missions, stores
//! and the like are marked there, and the page has only the values of the save.

use eframe::egui;
use super::super::super::window::{ManagerWindow, SaveEditorLoaded};
use super::super::chips::Chip;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::Icon;
use super::SaveEditorAction;
use crate::capabilities::search_words::SearchWords;
use crate::theme;
use std::cmp::Reverse;

/// So many categories fit on a line or two; the checklist itself has them all.
const SHOWN_CATEGORIES: usize = 8;

/// A category of the checklist with things that the search finds.
#[derive(Debug, PartialEq, Eq)]
struct FoundCategory
{
    id: String,
    name: String,
    count: usize,
}

/// The categories in which every word is found, in the name of a thing or in their own.
/// The one with the most comes first.
fn on_checklist(loaded: &SaveEditorLoaded, words: &str) -> Vec<FoundCategory>
{
    let words = SearchWords::new(words);
    let found = loaded.checklist.iter().map(|category| {
        // What the name of the category has is true of all that it lists.
        let left = words.left_by(&[&category.name]);
        let count = category.items.iter().filter(|item| return left.are_in(item)).count();
        return FoundCategory { id: category.id.clone(), name: category.name.clone(), count };
    });
    let mut found: Vec<FoundCategory> = found.filter(|category| return category.count > 0).collect();
    found.sort_by_key(|category| return Reverse(category.count));
    return found;
}

/// A line that leads to what the checklist has under these words, where it has any.
pub(super) fn save_editor_on_checklist(ui: &mut egui::Ui, loaded: &SaveEditorLoaded, words: &str, action: &mut Option<SaveEditorAction>)
{
    let found = on_checklist(loaded, words);
    if found.is_empty()
    {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted(ui, "On the checklist, where things are marked as done:"));
        for category in found.iter().take(SHOWN_CATEGORIES)
        {
            let chip = Chip::new(&category.name, false).icon(Icon::Completion).count(category.count.to_string());
            if chip.show(ui).explained(hints::save_editor::ON_CHECKLIST.named(category.name.as_str())).clicked()
            {
                *action = Some(SaveEditorAction::ShowOnChecklist { category: category.id.clone(), words: words.to_string() });
            }
        }
        if let Some(more) = found.len().checked_sub(SHOWN_CATEGORIES).filter(|more| return *more > 0)
        {
            ui.label(theme::muted(ui, format!("and {more} more")));
        }
    });
}

impl ManagerWindow
{
    /// Leave the editor for what its search found on the checklist of the same save.
    pub(super) fn show_on_checklist(&mut self, category: String, words: String)
    {
        let shown = self.completion.checklist.as_ref().map(|checklist| return &checklist.save.place);
        let place = self.save_editor.loaded.as_ref().map(|loaded| return &loaded.place);
        if let Some(place) = place.filter(|place| return shown != Some(*place)).cloned()
        {
            self.choose_save(Some(place));
        }
        if self.leaving.question.is_some()
        {
            // Marks of another save wait, and the user decides about them first.
            return;
        }
        self.list_in_checklist(words);
        self.completion.expanded.clear();
        self.completion.expanded.insert(category.clone());
        self.completion.just_opened = Some(category);
        self.close_editor();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::tests::{editor_on_sample, fixture_root};
    use crate::state::UiTab;
    use crate::window::SavePlace;

    #[test]
    fn a_search_leads_from_the_editor_to_the_checklist_of_the_same_save()
    {
        let root = fixture_root("on-checklist");
        let (mut window, path) = editor_on_sample(&root);
        let found = |window: &ManagerWindow, words: &str| return on_checklist(window.save_editor.loaded.as_ref().expect("the sample is open"), words);
        let tags = found(&window, "tag").into_iter().find(|category| return category.id == "tags").expect("the tags of the game");
        assert_eq!(tags.count, found(&window, "TAGS gang").first().map_or(0, |category| return category.count), "in whatever order and letters");
        assert!(tags.count > 1 && found(&window, "nothing of the kind").is_empty());

        window.save_editor_handle_action(Some(SaveEditorAction::ShowOnChecklist { category: tags.id, words: "tag".to_string() }));
        assert!(window.tab == UiTab::Completion && !window.save_editor.open, "the editor would lie over the page");
        assert_eq!((window.completion.search.as_str(), window.completion.expanded.contains("tags")), ("tag", true));
        assert_eq!(window.save_source.picked(), Some(&SavePlace::File(path)));
        std::fs::remove_dir_all(&root).expect("clean up");
    }
}
