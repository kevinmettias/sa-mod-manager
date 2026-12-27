//! What the player did since the save before, over the checklist.

use eframe::egui;
use super::ChecklistAction;
use super::super::human_datetime;
use super::super::super::san_andreas_mod_ui::{ChangedItem, SincePanelState};
use crate::workspace::{SetHistory, SetSave};

/// How tall the list gets before it scrolls.
const LIST_HEIGHT: f32 = 220.0;

/// How many earlier saves can be chosen here.
const LISTED_SAVES: usize = 40;

const PICKER_WIDTH: f32 = 190.0;

pub(super) fn since_before(
    ui: &mut egui::Ui,
    state: &mut SincePanelState,
    history: Option<&SetHistory>,
) -> Option<ChecklistAction>
{
    if let Some(error) = &state.error
    {
        ui.weak(format!("The save before could not be compared: {error}"));
    }
    let shown = state.shown.clone()?;
    let (done, undone): (Vec<&ChangedItem>, Vec<&ChangedItem>) =
        shown.items.iter().partition(|item| return item.is_done);
    let mut action = None;
    ui.horizontal(|ui| {
        ui.label("Since the save of");
        if let Some(history) = history
        {
            earlier_saves(ui, state, history, shown.written_unix);
        }
        else
        {
            ui.strong(human_datetime(shown.written_unix));
        }
        ui.strong(change_in_words(done.len(), undone.len()));
        if let Some((then, now)) = shown.game_percent.as_ref().filter(|(then, now)| return then != now)
        {
            ui.label(format!("and the game's percentage went from {then}% to {now}%"));
        }
    });
    if shown.items.is_empty()
    {
        return None;
    }
    ui.collapsing("What changed", |ui| {
        egui::ScrollArea::vertical().id_salt("since_before").max_height(LIST_HEIGHT).show(ui, |ui| {
            for (title, items) in [("Done", done), ("No longer done", undone)]
            {
                if items.is_empty()
                {
                    continue;
                }
                ui.weak(title);
                for item in items
                {
                    let text = format!("{}: {}", item.category, item.name);
                    let line = ui.add(egui::Label::new(text).selectable(false).sense(egui::Sense::click()));
                    if line.on_hover_text("Show it on the map").clicked()
                    {
                        action = Some(ChecklistAction::ShowOnMap { category: item.category_id.clone(), item: item.id.clone() });
                    }
                }
            }
        });
    });
    return action;
}

/// The earlier save to compare with.
fn earlier_saves(ui: &mut egui::Ui, state: &mut SincePanelState, history: &SetHistory, shown_unix: u64)
{
    let mut choice: Option<Option<SetSave>> = None;
    egui::ComboBox::from_id_salt("since_save")
        .width(PICKER_WIDTH)
        .selected_text(human_datetime(shown_unix))
        .show_ui(ui, |ui| {
            if ui.selectable_label(state.chosen().is_none(), "The save before").clicked()
            {
                choice = Some(None);
            }
            let saves = history.revisions.iter().flat_map(|revision| return revision.saves.iter());
            for save in saves.take(LISTED_SAVES)
            {
                let text = format!("{}   {}", human_datetime(save.written_unix), save.save.file_name());
                if ui.selectable_label(state.chosen() == Some(&save.save), text).clicked()
                {
                    choice = Some(Some(save.save.clone()));
                }
            }
        });
    if let Some(choice) = choice
    {
        state.choose(choice);
    }
}

fn change_in_words(done: usize, undone: usize) -> String
{
    let items = |count: usize| return if count == 1 { "1 item".to_string() } else { format!("{count} items") };
    return match (done, undone)
    {
        (0, 0) => "nothing on the checklist changed".to_string(),
        (done, 0) => format!("{} done", items(done)),
        (0, undone) => format!("{} no longer done", items(undone)),
        (done, undone) => format!("{} done, {} no longer done", items(done), items(undone)),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_change_is_told_in_words()
    {
        assert_eq!(change_in_words(0, 0), "nothing on the checklist changed");
        assert_eq!(change_in_words(1, 0), "1 item done");
        assert_eq!(change_in_words(3, 1), "3 items done, 1 item no longer done");
    }
}
