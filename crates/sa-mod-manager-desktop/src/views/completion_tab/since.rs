//! What the player did since the save before, over the checklist.

use eframe::egui;
use crate::views::page_parts::picker;
use super::ChecklistAction;
use super::story_card::item_link;
use super::super::cards::{card, fold, heading};
use super::super::local_datetime;
use super::super::icons::Icon;
use super::super::super::theme;
use super::super::super::window::{Checklist, SincePanelState};
use crate::capabilities::progress::ChangedItem;
use crate::workspace::{SaveHistory, SavePlace};

/// How many saves can be chosen here.
const LISTED_SAVES: usize = 40;

const PICKER_WIDTH: f32 = 190.0;

/// What was done between the shown save and another one the player had.
pub(super) fn since_card(
    ui: &mut egui::Ui,
    checklist: &Checklist,
    state: &mut SincePanelState,
    history: Option<&SaveHistory>,
) -> Option<ChecklistAction>
{
    if state.shown.is_none() && state.error.is_none()
    {
        return None;
    }
    return card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| heading(ui, Icon::Clock, "What changed"));
        since_line(ui, state, history);
        return what_changed(ui, checklist, state);
    });
}

/// The line that says how much lies between the shown save and another one,
/// with the choice of that other one.
fn since_line(ui: &mut egui::Ui, state: &mut SincePanelState, history: Option<&SaveHistory>)
{
    if let Some(error) = &state.error
    {
        ui.weak(format!("The save before could not be compared: {error}"));
    }
    let Some(shown) = state.shown.clone() else
    {
        return;
    };
    let done = shown.items.iter().filter(|item| return item.is_done).count();
    let undone = shown.items.len().saturating_sub(done);
    ui.horizontal_wrapped(|ui| {
        ui.label(if shown.is_later { "Until the save of" } else { "Since the save of" });
        if let Some(history) = history
        {
            other_saves(ui, state, history, shown.written_unix);
        }
        else
        {
            ui.strong(local_datetime(shown.written_unix));
        }
        let mut words = egui::text::LayoutJob::default();
        let color = ui.visuals().text_color();
        let changed = egui::TextFormat::simple(theme::strong_font(ui.style(), theme::BODY_SIZE), color);
        words.append(&change_in_words(done, undone), 0.0, changed);
        if let Some((then, now)) = shown.game_percent.as_ref().filter(|(then, now)| return then != now)
        {
            let text = format!(" and the game's percentage went from {then}% to {now}%");
            words.append(&text, 0.0, egui::TextFormat::simple(egui::TextStyle::Body.resolve(ui.style()), color));
        }
        ui.label(words);
    });
}

/// The changes by name, folded in until somebody wants to see them.
fn what_changed(ui: &mut egui::Ui, checklist: &Checklist, state: &SincePanelState) -> Option<ChecklistAction>
{
    let shown = state.shown.as_ref().filter(|shown| return !shown.items.is_empty() || !shown.opened.is_empty())?;
    let (done, undone): (Vec<&ChangedItem>, Vec<&ChangedItem>) =
        shown.items.iter().partition(|item| return item.is_done);
    let mut action = None;
    let title = if shown.is_later { "What changed until that save" } else { "What changed since that save" };
    fold(title).id_salt("since_changes").show(ui, |ui| {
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
        if !shown.opened.is_empty()
        {
            ui.weak("Can be done now and could not before");
        }
        for item in &shown.opened
        {
            action = item_link(ui, checklist, item, Some(&item.category)).or(action.take());
        }
    });
    return action;
}

/// The other save to compare with.
fn other_saves(ui: &mut egui::Ui, state: &mut SincePanelState, history: &SaveHistory, shown_unix: u64)
{
    let mut choice: Option<Option<SavePlace>> = None;
    // A line that wraps gives the width of a whole line as the available one.
    let room = ui.available_size_before_wrap().x;
    picker("since_save")
        .width(room.min(PICKER_WIDTH))
        .selected_text(local_datetime(shown_unix))
        .show_ui(ui, |ui| {
            if ui.selectable_label(state.chosen().is_none(), "The save before").clicked()
            {
                choice = Some(None);
            }
            // A save that several revisions hold is one save.
            for save in history.saves().iter().rev().take(LISTED_SAVES)
            {
                let text = format!("{}   {}", local_datetime(save.written_unix), save.place.file_name());
                if ui.selectable_label(state.chosen() == Some(&save.place), text).clicked()
                {
                    choice = Some(Some(save.place.clone()));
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
