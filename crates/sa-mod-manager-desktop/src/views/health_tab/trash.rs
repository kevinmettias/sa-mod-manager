//! What was removed and can still be brought back.

use eframe::egui;
use crate::views::switch::switch_line;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::moments::when;
use super::super::page_parts::{ListLine, LongList, counted, list_lines, told};
use super::human_bytes;
use crate::prelude::TrashBatch;
use crate::theme::colors;

/// So many removals are listed before somebody asks for the rest.
const FIRST_BATCHES: usize = 6;

/// So many things of a batch are named in its hint.
const NAMED_IN_HINT: usize = 12;

/// Where the things in a batch were.
fn what_is_in(batch: &TrashBatch) -> String
{
    let mut lines: Vec<String> = batch.entries.iter().take(NAMED_IN_HINT).map(|entry| return entry.original.clone()).collect();
    let others = batch.entries.len().saturating_sub(NAMED_IN_HINT);
    if others > 0
    {
        lines.push(format!("and {others} more"));
    }
    return lines.join("\n");
}

/// What a removal is called: the last name of the place where its first thing was, and how
/// many more there are.
fn name_of(batch: &TrashBatch) -> String
{
    let first = batch.entries.first().and_then(|entry| return entry.original.rsplit(['/', '\\']).find(|part| return !part.is_empty()));
    let Some(first) = first else
    {
        return batch.name.clone();
    };
    return match batch.entries.len().saturating_sub(1)
    {
        0 => first.to_string(),
        others => format!("{first} and {others} more"),
    };
}

impl ManagerWindow
{
    pub(in crate::views) fn trash_panel(&mut self, ui: &mut egui::Ui)
    {
        if !self.trash_checked
        {
            self.refresh_trash();
        }
        if self.trash_batches.is_empty()
        {
            told(ui, "The trash is empty. What you remove here is kept in it until you empty it.");
            return;
        }
        let mut wants_empty = false;
        ui.horizontal(|ui| {
            let bytes = self.trash_batches.iter().fold(0_u64, |sum, batch| return sum.saturating_add(batch.bytes));
            let words = format!("{}, {}", counted(self.trash_batches.len(), "removal", "removals"), human_bytes(bytes));
            ui.label(crate::theme::muted(ui, words)).explained(&hints::health::TRASH_SIZE);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Icon::Reload, &hints::health::TRASH_READ).clicked()
                {
                    self.refresh_trash();
                }
                wants_empty = labeled_button(ui, Icon::Remove, hints::health::TRASH_EMPTY.name, Weight::Plain).explained(&hints::health::TRASH_EMPTY).clicked();
            });
        });
        let mut restore: Option<String> = None;
        let list = LongList::new(ui, "trash", [self.trash_batches.len(), FIRST_BATCHES]);
        list_lines(ui, |ui| {
            for batch in self.trash_batches.iter().take(list.shown(ui))
            {
                let (title, removed) = (name_of(batch), when(batch.created_unix));
                let about = format!("{removed}  \u{b7}  {}", human_bytes(batch.bytes));
                let line = ListLine { icon: Icon::Remove, color: colors(ui).muted, title: &title, told: &about, is_chosen: false };
                let response = line.show(ui, |ui| {
                    let why_not = batch.error.as_deref().unwrap_or_default();
                    if labeled_button(ui, Icon::Undo, "Bring back", Weight::Plain).explained(hints::health::TRASH_RESTORE.refused(why_not)).clicked()
                    {
                        restore = Some(batch.name.clone());
                    }
                });
                response.explained(hints::health::TRASH_BATCH.named(&title).now(what_is_in(batch)));
            }
        });
        list.more_button(ui);
        switch_line(ui, &mut self.force_trash_restore, hints::health::REPLACE_EXISTING.name).explained(&hints::health::REPLACE_EXISTING);
        if let Some(name) = restore
        {
            self.request_restore_trash(&name);
        }
        if wants_empty
        {
            self.request_empty_trash();
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_removal_is_called_by_what_was_removed()
    {
        let batch = |places: &[&str]| -> TrashBatch {
            let entry = |place: &&str| return serde_json::from_value(serde_json::json!({ "original": place, "trashed": "", "kind": "file" })).expect("an entry");
            let entries = places.iter().map(entry).collect();
            return TrashBatch { name: "1797-1".to_string(), path: String::new(), created_unix: 1, in_progress: false, entries, bytes: 1, error: None };
        };
        assert_eq!(name_of(&batch(&["mods/sky/"])), "sky");
        assert_eq!(name_of(&batch(&["C:\\game\\sky.asi", "b", "c"])), "sky.asi and 2 more");
        assert_eq!(name_of(&batch(&[])), "1797-1");
    }
}
