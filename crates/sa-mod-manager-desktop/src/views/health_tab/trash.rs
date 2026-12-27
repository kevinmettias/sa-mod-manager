//! What was removed and can still be brought back.

use eframe::egui;
use crate::views::switch::switch_line;
use super::super::super::window::ManagerWindow;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::moments::ago;
use super::super::page_parts::{ListLine, told};
use super::{human_bytes, local_datetime};
use crate::theme::colors;

/// Trash batches listed in the Health tab before the list is truncated.
pub(in crate::views) const TRASH_VISIBLE_BATCHES: usize = 20;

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
            if ui.button("Refresh").clicked()
            {
                self.refresh_trash();
            }
            switch_line(ui, &mut self.force_trash_restore, "Replace files that exist now")
                .on_hover_text(
                    "Without this, a restore refuses before moving anything when an original \
                     path already exists.",
                );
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
                if labeled_button(ui, Icon::Clock, "Restore", Weight::Plain).clicked()
                {
                    restore = Some(batch.name.clone());
                }
            });
            response.on_hover_text(local_datetime(batch.created_unix));
        }
        let hidden_batches = self.trash_batches.len().saturating_sub(TRASH_VISIBLE_BATCHES);
        if hidden_batches > 0
        {
            ui.weak(format!("{hidden_batches} more batch(es) not shown"));
        }
        if let Some(name) = restore
        {
            self.request_restore_trash(&name);
        }
        if ui
            .button("Empty all trash")
            .on_hover_text("Permanently delete every trash batch; cannot be undone")
            .clicked()
        {
            self.request_empty_trash();
        }
    }
}
