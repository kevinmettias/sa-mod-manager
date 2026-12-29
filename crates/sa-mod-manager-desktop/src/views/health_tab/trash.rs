//! What was removed and can still be brought back.

use eframe::egui;
use crate::views::switch::switch_line;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::moments::ago;
use super::super::page_parts::{ListLine, told};
use super::{human_bytes, local_datetime};
use crate::prelude::TrashBatch;
use crate::theme::colors;

/// Trash batches listed in the Health tab before the list is truncated.
pub(in crate::views) const TRASH_VISIBLE_BATCHES: usize = 20;

/// So many things of a batch are named in its hint.
const NAMED_IN_HINT: usize = 12;

/// When a batch was made, and where the things in it were.
fn what_is_in(batch: &TrashBatch) -> String
{
    let mut lines = vec![local_datetime(batch.created_unix)];
    lines.extend(batch.entries.iter().take(NAMED_IN_HINT).map(|entry| return entry.original.clone()));
    let others = batch.entries.len().saturating_sub(NAMED_IN_HINT);
    if others > 0
    {
        lines.push(format!("and {others} more"));
    }
    return lines.join("\n");
}

impl ManagerWindow
{
    pub(in crate::views) fn trash_panel(&mut self, ui: &mut egui::Ui)
    {
        let categories = self.content_categories();
        let loader_label = categories.loader_folders().label();
        if !self.trash_checked
        {
            self.refresh_trash();
        }
        told(ui, &format!(
            "Removed mods, old journals/backups and stale {loader_label} sections move to a \
             restorable trash batch instead of being deleted."
        ));
        ui.horizontal(|ui| {
            if ui.button("Refresh").explained(&hints::health::TRASH_READ).clicked()
            {
                self.refresh_trash();
            }
            switch_line(ui, &mut self.force_trash_restore, hints::health::REPLACE_EXISTING.name).explained(&hints::health::REPLACE_EXISTING);
        });
        if self.trash_batches.is_empty()
        {
            told(ui, "Trash is empty.");
            return;
        }
        let mut restore: Option<String> = None;
        for batch in self.trash_batches.iter().take(TRASH_VISIBLE_BATCHES)
        {
            let count = if batch.entries.len() == 1 { "1 thing".to_string() } else { format!("{} things", batch.entries.len()) };
            let about = format!("{count}  ·  {}  ·  {}", human_bytes(batch.bytes), batch.name);
            let when = ago(batch.created_unix);
            let line = ListLine { icon: Icon::Remove, color: colors(ui).muted, title: &when, told: &about, is_chosen: false };
            let response = line.show(ui, |ui| {
                let why_not = batch.error.as_deref().unwrap_or_default();
                if labeled_button(ui, Icon::Clock, "Restore", Weight::Plain).explained(hints::health::TRASH_RESTORE.refused(why_not)).clicked()
                {
                    restore = Some(batch.name.clone());
                }
            });
            response.explained(hints::health::TRASH_BATCH.named(&when).now(what_is_in(batch)));
        }
        let hidden_batches = self.trash_batches.len().saturating_sub(TRASH_VISIBLE_BATCHES);
        if hidden_batches > 0
        {
            ui.weak(format!("{hidden_batches} more batch(es) not shown")).explained(&hints::health::TRASH_MORE);
        }
        if let Some(name) = restore
        {
            self.request_restore_trash(&name);
        }
        if ui
            .button("Empty all trash")
            .explained(&hints::health::TRASH_EMPTY)
            .clicked()
        {
            self.request_empty_trash();
        }
    }
}
