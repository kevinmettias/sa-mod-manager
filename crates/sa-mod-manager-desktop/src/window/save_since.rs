//! What the player did between two saves of a profile's save set: the shown one
//! and the one before it, or another one the user chose.

use eframe::egui;
use super::completion_panel::Checklist;
use super::panel_load::PanelLoad;
use super::save_source::{SavePlace, SaveRequest};
use crate::capabilities::progress::{ChangedItem, StoryItem, changed_items};
use crate::workspace::{
    ListedSetSave, SaveReading, SetHistory, SetSave, ShownSave, active_environment_root, profile_set_history, save_before,
};
use std::sync::Arc;

/// The shown save against another one.
#[derive(Clone, Debug)]
pub(crate) struct SinceBefore
{
    /// The other save, and when it was written.
    pub(crate) save: SetSave,
    pub(crate) written_unix: u64,
    /// The player had it after the shown one: the changes lead from the shown
    /// save to it.
    pub(crate) is_later: bool,
    pub(crate) items: Vec<ChangedItem>,
    /// What can be done in the later of the two and could not in the earlier.
    pub(crate) opened: Vec<StoryItem>,
    /// The game's own percentage in the earlier of the two and in the later.
    pub(crate) game_percent: Option<(String, String)>,
}

/// What a comparison found.
#[derive(Default)]
struct Comparison
{
    /// `None` when the save has nothing before it.
    shown: Option<SinceBefore>,
    /// The chosen save is no longer in the set.
    is_choice_gone: bool,
}

/// The shown save of the set, and the one chosen to compare it with.
type Asked = (SetSave, Option<SetSave>);

#[derive(Default)]
pub(crate) struct SincePanelState
{
    /// `None` when the save has nothing before it.
    pub(crate) shown: Option<SinceBefore>,
    pub(crate) error: Option<String>,
    /// The save to compare with, when the user chose one.
    chosen: Option<SetSave>,
    asked: Option<Asked>,
    load: PanelLoad<Comparison>,
}

impl SincePanelState
{
    pub(crate) fn choose(&mut self, save: Option<SetSave>)
    {
        self.chosen = save;
    }

    pub(crate) fn chosen(&self) -> Option<&SetSave>
    {
        return self.chosen.as_ref();
    }

    pub(crate) fn is_loading(&self) -> bool
    {
        return self.load.is_running();
    }

    /// Compare again when another save is shown or chosen.
    pub(super) fn follow(&mut self, context: &egui::Context, checklist: Option<&Checklist>, request: &SaveRequest)
    {
        if let Some(result) = self.load.take_finished()
        {
            self.take(result);
        }
        let Some(checklist) = checklist else
        {
            return;
        };
        let Some((save, chosen)) = self.to_compare(&checklist.save.place) else
        {
            return;
        };
        self.load.abandon();
        let reading = checklist.reading();
        let request = request.clone();
        self.load.start_if_behind(context, 0, move || return compare(&request, &save, chosen.as_ref(), &reading));
    }

    /// What has to be compared now that the save at `place` is shown; `None`
    /// when that was asked already, or cannot be.
    fn to_compare(&mut self, place: &SavePlace) -> Option<Asked>
    {
        let SavePlace::InSet(save) = place else
        {
            // Files in a folder can be different playthroughs.
            (self.shown, self.error, self.asked) = (None, None, None);
            self.load.abandon();
            return None;
        };
        let wanted = (save.clone(), self.chosen.clone());
        if self.asked.as_ref() == Some(&wanted)
        {
            return None;
        }
        (self.shown, self.error, self.asked) = (None, None, Some(wanted.clone()));
        return Some(wanted);
    }

    fn take(&mut self, result: Result<Comparison, String>)
    {
        match result
        {
            Ok(comparison) =>
            {
                if comparison.is_choice_gone
                {
                    // It was compared with the save before, as without a choice.
                    self.chosen = None;
                    if let Some((_, chosen)) = &mut self.asked
                    {
                        *chosen = None;
                    }
                }
                (self.shown, self.error) = (comparison.shown, None);
            }
            Err(error) => (self.shown, self.error) = (None, Some(error)),
        }
    }
}

/// Compare the shown save with the chosen one, or with the one before it.
fn compare(
    request: &SaveRequest,
    save: &SetSave,
    chosen: Option<&SetSave>,
    reading: &SaveReading,
) -> Result<Comparison, String>
{
    let root = &request.install_root;
    let history =
        profile_set_history(root, request.profile().unwrap_or_default()).map_err(|error| return error.to_string())?;
    let Some(history) = history else
    {
        return Ok(Comparison::default());
    };
    let codec_root = active_environment_root(root);
    let read = |save: &SetSave| {
        return SaveReading::of(save, &codec_root).map(Arc::new).map_err(|error| return error.to_string());
    };
    // The choice stays when another save is opened. That one can be the chosen
    // save itself, or of another episode, which has a checklist of its own.
    let is_other = |listed: &&ListedSetSave| return history.content_of(&listed.save) != history.content_of(save);
    let chosen_save = match chosen.and_then(|chosen| return saved_as(&history, chosen)).filter(is_other)
    {
        Some(listed) => Some((listed, read(&listed.save)?)).filter(|(_, other)| return other.has_checklist_of(reading)),
        None => None,
    };
    let is_choice_gone = chosen.is_some() && chosen_save.is_none();
    let other = match chosen_save
    {
        Some((listed, other)) =>
        {
            let is_later = history.comes_after(root, &listed.save, save);
            Some((listed.clone(), other, is_later))
        }
        None => save_before(&history, root, ShownSave { in_set: Some(save), reading }, read)
            .map(|(listed, reading)| return (listed, reading, false)),
    };
    return Ok(Comparison {
        shown: other.map(|(listed, other, is_later)| return against(reading, &other, listed, is_later)),
        is_choice_gone,
    });
}

/// The changes from the earlier of the two saves to the later one.
fn against(shown: &SaveReading, other: &SaveReading, listed: ListedSetSave, is_later: bool) -> SinceBefore
{
    let (then, now) = if is_later { (shown, other) } else { (other, shown) };
    return SinceBefore {
        save: listed.save,
        written_unix: listed.written_unix,
        is_later,
        items: changed_items(then.evaluated(), now.evaluated()),
        opened: match (then.story(), now.story())
        {
            (Some(then), Some(now)) => now.opened_since(then),
            _ => Vec::new(),
        },
        game_percent: then.game_percent_text().zip(now.game_percent_text()),
    };
}

fn saved_as<'h>(history: &'h SetHistory, chosen: &SetSave) -> Option<&'h ListedSetSave>
{
    let mut saves = history.revisions.iter().flat_map(|revision| return revision.saves.iter());
    return saves.find(|save| return save.save == *chosen);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::progress::{ManualMarks, SaveToCheck, load_checklist};
    use crate::prelude::{Path, PathBuf, fs};

    fn saved(name: &str) -> SetSave
    {
        return SetSave {
            game_root: PathBuf::from("X:/no-such-game"),
            set: "main".to_string(),
            revision: "first".to_string(),
            folder: "saves".to_string(),
            file: name.to_string(),
        };
    }

    #[test]
    fn a_save_is_compared_again_after_a_file_was_looked_at()
    {
        let mut since = SincePanelState::default();
        let in_set = SavePlace::InSet(saved("played"));
        assert_eq!(since.to_compare(&in_set), Some((saved("played"), None)));
        assert_eq!(since.to_compare(&in_set), None, "once is enough");
        assert_eq!(since.to_compare(&SavePlace::File(PathBuf::from("other"))), None);
        assert_eq!(since.to_compare(&in_set), Some((saved("played"), None)), "its line had gone");
    }

    #[test]
    fn a_choice_that_is_gone_gives_way_to_the_save_before()
    {
        let mut since = SincePanelState::default();
        since.choose(Some(saved("removed")));
        let in_set = SavePlace::InSet(saved("played"));
        assert!(since.to_compare(&in_set).is_some());
        let reading = reading(false);
        let listed = ListedSetSave { save: saved("before"), written_unix: 10, bytes: 1, content: PathBuf::new() };
        let shown = Some(against(&reading, &reading, listed, false));
        since.take(Ok(Comparison { shown, is_choice_gone: true }));
        assert!(since.chosen().is_none());
        assert_eq!(since.shown.as_ref().map(|shown| return shown.save.file_name()), Some("before"));
        assert_eq!(since.to_compare(&in_set), None, "it is compared already");
    }

    /// The checklist of a package's sample save, with one tag more or not.
    fn reading(has_one_more: bool) -> SaveReading
    {
        let path = crate::test_support::repository_root().join("packages/gta-sa/fixtures/progress_fixture.b");
        let bytes = fs::read(&path).expect("the package has a sample save");
        let nothing_beside = |_: &str| return Ok(None);
        let save = SaveToCheck { path: &path, bytes: &bytes, beside: &nothing_beside };
        let checklist = load_checklist(&save, Path::new("X:/no-such-game")).expect("it reads").expect("it has a checklist");
        let mut report = checklist.report(&ManualMarks::default());
        let tags = report.categories.iter_mut().find(|category| return category.id == "tags").expect("the tags");
        if has_one_more
        {
            *tags.item_states.get_mut(50).expect("tag 50") = Some(true);
            report.game_percent = Some(serde_json::json!(99.0));
        }
        return SaveReading::of_shown(&checklist, &report);
    }

    #[test]
    fn changes_lead_from_the_earlier_save_to_the_later_one()
    {
        let (shown, other) = (reading(false), reading(true));
        let listed = || return ListedSetSave { save: saved("other"), written_unix: 10, bytes: 1, content: PathBuf::new() };
        let until = against(&shown, &other, listed(), true);
        assert!(until.is_later && until.items.iter().all(|item| return item.is_done));
        assert_eq!(until.items.len(), 1);
        assert_eq!(until.game_percent.map(|(_, now)| return now).as_deref(), Some("99"));
        let since = against(&shown, &other, listed(), false);
        assert!(since.items.iter().all(|item| return !item.is_done), "the shown save lacks what the earlier one had");
        assert_eq!(since.game_percent.map(|(then, _)| return then).as_deref(), Some("99"));
    }
}
