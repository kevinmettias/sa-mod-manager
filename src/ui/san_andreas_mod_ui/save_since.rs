//! What the player did between two saves of a profile's save set: the shown one
//! and the one before it, or an earlier one the user chose.

use eframe::egui;
use super::completion_panel::Checklist;
use super::panel_load::PanelLoad;
use super::save_source::{SavePlace, SaveRequest};
use crate::capabilities::progress::{ManualMarks, ProgressReport};
use crate::workspace::{ListedSetSave, SetHistory, SetSave, profile_set_history};

/// One item that reads differently in the two saves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct ChangedItem
{
    pub(in crate::ui) category_id: String,
    pub(in crate::ui) category: String,
    pub(in crate::ui) id: String,
    pub(in crate::ui) name: String,
    pub(in crate::ui) is_done: bool,
}

/// The shown save against an earlier one.
#[derive(Clone, Debug)]
pub(in crate::ui) struct SinceBefore
{
    /// When the earlier save was written.
    pub(in crate::ui) written_unix: u64,
    pub(in crate::ui) items: Vec<ChangedItem>,
    /// The game's own percentage then and now.
    pub(in crate::ui) game_percent: Option<(String, String)>,
}

#[derive(Default)]
pub(in crate::ui) struct SincePanelState
{
    /// `None` when the save has nothing before it.
    pub(in crate::ui) shown: Option<SinceBefore>,
    pub(in crate::ui) error: Option<String>,
    /// The earlier save to compare with, when the user chose one.
    chosen: Option<SetSave>,
    asked: Option<(SavePlace, Option<SetSave>)>,
    load: PanelLoad<Option<SinceBefore>>,
}

impl SincePanelState
{
    pub(in crate::ui) fn choose(&mut self, save: Option<SetSave>)
    {
        self.chosen = save;
    }

    pub(in crate::ui) fn chosen(&self) -> Option<&SetSave>
    {
        return self.chosen.as_ref();
    }

    /// Compare again when another save is shown or chosen.
    pub(super) fn follow(&mut self, context: &egui::Context, checklist: Option<&Checklist>, request: &SaveRequest)
    {
        if let Some(result) = self.load.take_finished()
        {
            match result
            {
                Ok(shown) => (self.shown, self.error) = (shown, None),
                Err(error) => (self.shown, self.error) = (None, Some(error)),
            }
        }
        let Some(checklist) = checklist else
        {
            return;
        };
        let SavePlace::InSet(save) = &checklist.save.place else
        {
            // Files in a folder can be different playthroughs.
            self.shown = None;
            return;
        };
        let wanted = (checklist.save.place.clone(), self.chosen.clone());
        if self.asked.as_ref() == Some(&wanted)
        {
            return;
        }
        self.asked = Some(wanted);
        self.shown = None;
        self.error = None;
        self.load.abandon();
        let (save, chosen, report) = (save.clone(), self.chosen.clone(), checklist.report.clone());
        let names = Names::of(checklist);
        let request = request.clone();
        self.load.start_if_behind(context, 0, move || {
            let history = profile_set_history(&request.install_root, request.profile().unwrap_or_default())
                .map_err(|error| return error.to_string())?;
            let Some(before) = history.as_ref().and_then(|history| return earlier_save(history, &save, chosen.as_ref())) else
            {
                return Ok(None);
            };
            let then = Checklist::read(&request.of(before.save.clone().into()), &ManualMarks::default())?;
            return Ok(Some(SinceBefore {
                written_unix: before.written_unix,
                items: names.changed(&then, &report),
                game_percent: then.report.game_percent_text().zip(report.game_percent_text()),
            }));
        });
    }
}

/// The save to compare `shown` with: the chosen one, or the one the player had
/// before it.
fn earlier_save<'h>(history: &'h SetHistory, shown: &SetSave, chosen: Option<&SetSave>) -> Option<&'h ListedSetSave>
{
    let Some(chosen) = chosen else
    {
        return history.before(shown);
    };
    return history
        .revisions
        .iter()
        .flat_map(|revision| return revision.saves.iter())
        .find(|save| return save.save == *chosen);
}

/// The names of the shown checklist's items, category by category.
struct Names
{
    categories: Vec<(String, String, Vec<(String, String)>)>,
}

impl Names
{
    fn of(checklist: &Checklist) -> Self
    {
        let categories = checklist.data.progress.categories.iter().map(|category| {
            let items = category.items.iter().map(|item| return (item.id.clone(), item.name.clone())).collect();
            return (category.id.clone(), category.name.clone(), items);
        });
        return Self { categories: categories.collect() };
    }

    /// The items that both saves tell about, and tell different things.
    fn changed(&self, then: &Checklist, now: &ProgressReport) -> Vec<ChangedItem>
    {
        let mut changed = Vec::new();
        for ((category_id, category, items), now) in self.categories.iter().zip(&now.categories)
        {
            let old = then.data.progress.categories.iter().zip(&then.report.categories);
            let Some((old_items, old)) = old.into_iter().find(|(old, _)| return old.id == *category_id) else
            {
                continue;
            };
            for ((id, name), is_done) in items.iter().zip(&now.item_states)
            {
                let at = old_items.items.iter().position(|item| return item.id == *id);
                let was_done = at.and_then(|at| return old.item_states.get(at).copied().flatten());
                if let (Some(was_done), Some(is_done)) = (was_done, *is_done)
                    && was_done != is_done
                {
                    changed.push(ChangedItem {
                        category_id: category_id.clone(),
                        category: category.clone(),
                        id: id.clone(),
                        name: name.clone(),
                        is_done,
                    });
                }
            }
        }
        return changed;
    }
}
