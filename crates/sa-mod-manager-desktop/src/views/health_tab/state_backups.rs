//! Copies of the manager's own records: profiles, configs, settings and metadata.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::chips::badge;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{ListLine, told};
use super::{HEALTH_LIST_LIMIT, human_bytes, local_datetime};
use crate::theme::colors;

impl ManagerWindow
{
    pub(in crate::views) fn state_backups_panel(&mut self, ui: &mut egui::Ui)
    {
        if !self.state_backups_checked
        {
            self.refresh_state_backups();
        }
        told(
            ui,
            "Verified snapshots of profiles, mod configs, settings and metadata. Game files \
             and the mod library keep their own journals, trash, environment and version \
             backups.",
        );
        ui.weak(format!(
            "Automatic snapshots: {}; keep {} (config: state_backup_mode/state_backup_keep)",
            crate::settings::state_backup_mode(),
            crate::settings::state_backup_keep()
        )).explained(&hints::health::BACKUP_MODE);
        ui.horizontal(|ui| {
            if ui.button("Create now").explained(&hints::health::BACKUP_CREATE).clicked()
            {
                self.create_state_backup_now();
            }
            if ui.button("Refresh").explained(&hints::health::BACKUP_READ).clicked()
            {
                self.refresh_state_backups();
            }
            let why_not = if self.state_backup_selected.is_empty() { "No copy is chosen in the list yet" } else { "" };
            if ui.button("Verify").explained(hints::health::BACKUP_VERIFY.refused(why_not)).clicked()
            {
                self.verify_state_backup_selected();
            }
            if ui.button("Prune").explained(&hints::health::BACKUP_PRUNE).clicked()
            {
                self.request_prune_state_backups();
            }
        });
        if self.state_backups.is_empty()
        {
            told(ui, "No state backups yet.");
            return;
        }
        let mut restore: Option<String> = None;
        for backup in self.state_backups.iter().take(HEALTH_LIST_LIMIT)
        {
            let is_chosen = self.state_backup_selected == backup.id;
            let files = if backup.files == 1 { "1 file".to_string() } else { format!("{} files", backup.files) };
            let about = format!("{files}  ·  {}  ·  {}", human_bytes(backup.bytes), backup.reason);
            let line = ListLine { icon: Icon::Copy, color: colors(ui).muted, title: &backup.id, told: &about, is_chosen };
            let mut is_on_badge = false;
            let response = line.show(ui, |ui| {
                if !backup.in_progress && labeled_button(ui, Icon::Clock, "Restore", Weight::Plain).explained(&hints::health::BACKUP_RESTORE).clicked()
                {
                    restore = Some(backup.id.clone());
                }
                if !is_chosen && labeled_button(ui, Icon::Check, "Choose", Weight::Plain).explained(&hints::health::BACKUP_CHOOSE).clicked()
                {
                    self.state_backup_selected = backup.id.clone();
                }
                if backup.in_progress
                {
                    is_on_badge = badge(ui, "Incomplete", colors(ui).warning).explained(&hints::health::BACKUP_INCOMPLETE).contains_pointer();
                }
            });
            // Of two hints for one place the first would never be seen.
            if !is_on_badge
            {
                response.explained(hints::health::BACKUP.named(&backup.id).now(format!("Made {}", local_datetime(backup.created_unix))));
            }
            if let Some(error) = &backup.error
            {
                ui.weak(format!("error: {error}")).explained(&hints::health::BACKUP_ERROR);
            }
        }
        if let Some(id) = restore
        {
            self.request_restore_state_backup(&id);
        }
    }
}
