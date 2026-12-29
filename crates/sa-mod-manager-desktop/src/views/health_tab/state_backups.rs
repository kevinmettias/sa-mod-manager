//! Copies of the manager's own records: profiles, configs, settings and metadata.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::chips::badge;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::moments::when;
use super::super::page_parts::{ListLine, LongList, counted, list_lines, told, told_line};
use super::human_bytes;
use crate::theme::colors;

/// So many copies are listed before somebody asks for the rest.
const FIRST_BACKUPS: usize = 6;

/// When copies are made by themselves, and how many stay.
fn mode_in_words(mode: &str, keep: usize) -> String
{
    return match mode
    {
        "every-write" => format!("Before every change a copy is made by itself. The newest {keep} are kept."),
        "destructive-only" => format!("Before large steps, such as deleting a profile, a copy is made by itself. The newest {keep} are kept."),
        "off" => "No copy is made by itself. It is switched off in the settings.".to_string(),
        other => format!("Copies are made by the rule {other}. The newest {keep} are kept."),
    };
}

/// What a copy was made before, in words. `profile_name` gives the name that a profile is
/// shown by.
fn reason_in_words(reason: &str, profile_name: impl Fn(&str) -> String) -> String
{
    let (kind, of) = reason.split_once(':').unwrap_or((reason, ""));
    return match (kind, of)
    {
        ("ui" | "manual", _) => "made by you".to_string(),
        ("active-profile", _) => "before another profile was chosen".to_string(),
        ("profile", profile) => format!("before {} was changed", profile_name(profile)),
        ("delete-profile", profile) => format!("before {} was deleted", profile_name(profile)),
        ("separators", profile) => format!("before the headings of {} were changed", profile_name(profile)),
        ("loader-priorities", profile) => format!("before the order of {} was changed", profile_name(profile)),
        ("mod-config" | "mod-update-config", of) => format!("before the setup of {of} was changed"),
        ("repair-mod-config", of) => format!("before the setup of {of} was repaired"),
        ("display-meta", _) => "before the names of the mods were updated".to_string(),
        ("mod-meta", _) => "before the notes on a mod were changed".to_string(),
        ("update-apply" | "update-batch", _) => "before an update".to_string(),
        ("import-profile-bundle", _) => "before a profile was imported".to_string(),
        ("health-put-aside", _) => "before a finding was put aside".to_string(),
        (_, "") => kind.replace('-', " "),
        (_, of) => format!("{}, {of}", kind.replace('-', " ")),
    };
}

impl ManagerWindow
{
    pub(in crate::views) fn state_backups_panel(&mut self, ui: &mut egui::Ui)
    {
        if !self.state_backups_checked
        {
            self.refresh_state_backups();
        }
        let mode = mode_in_words(crate::settings::state_backup_mode(), crate::settings::state_backup_keep());
        told_line(ui, &mode).explained(&hints::health::BACKUP_MODE);
        ui.horizontal(|ui| {
            if labeled_button(ui, Icon::Copy, hints::health::BACKUP_CREATE.name, Weight::Plain).explained(&hints::health::BACKUP_CREATE).clicked()
            {
                self.create_state_backup_now();
            }
            if labeled_button(ui, Icon::Remove, hints::health::BACKUP_PRUNE.name, Weight::Plain).explained(&hints::health::BACKUP_PRUNE).clicked()
            {
                self.request_prune_state_backups();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Icon::Reload, &hints::health::BACKUP_READ).clicked()
                {
                    self.refresh_state_backups();
                }
            });
        });
        if self.state_backups.is_empty()
        {
            told(ui, "There is no copy yet.");
            return;
        }
        let (mut restore, mut verify): (Option<String>, Option<String>) = (None, None);
        let list = LongList::new(ui, "state_backups", [self.state_backups.len(), FIRST_BACKUPS]);
        list_lines(ui, |ui| {
            for backup in self.state_backups.iter().take(list.shown(ui))
            {
                let title = when(backup.created_unix);
                let reason = reason_in_words(&backup.reason, |profile| return self.profile_label(profile));
                let about = format!("{reason}  \u{b7}  {}", human_bytes(backup.bytes));
                let line = ListLine { icon: Icon::Copy, color: colors(ui).muted, title: &title, told: &about, is_chosen: false };
                let mut is_on_badge = false;
                let response = line.show(ui, |ui| {
                    if backup.in_progress
                    {
                        is_on_badge = badge(ui, "Incomplete", colors(ui).warning).explained(&hints::health::BACKUP_INCOMPLETE).contains_pointer();
                        return;
                    }
                    if labeled_button(ui, Icon::Undo, "Go back to it", Weight::Plain).explained(&hints::health::BACKUP_RESTORE).clicked()
                    {
                        restore = Some(backup.id.clone());
                    }
                    if icon_button(ui, Icon::Check, &hints::health::BACKUP_VERIFY).clicked()
                    {
                        verify = Some(backup.id.clone());
                    }
                });
                // Of two hints for one place the first would never be seen.
                if !is_on_badge
                {
                    let now = format!("{}\nIts number is {}", counted(backup.files, "file", "files"), backup.id);
                    response.explained(hints::health::BACKUP.named(&title).now(now));
                }
                if let Some(error) = &backup.error
                {
                    told_line(ui, &format!("It cannot be read: {error}")).explained(&hints::health::BACKUP_ERROR);
                }
            }
        });
        list.more_button(ui);
        if let Some(id) = verify
        {
            self.state_backup_selected = id;
            self.verify_state_backup_selected();
        }
        if let Some(id) = restore
        {
            self.request_restore_state_backup(&id);
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_copy_says_what_it_was_made_before()
    {
        let said = |reason: &str| return reason_in_words(reason, |profile| return if profile == "vanilla-plus" { "Vanilla Plus".to_string() } else { profile.to_string() });
        assert_eq!(said("active-profile"), "before another profile was chosen");
        assert_eq!(said("profile:vanilla-plus"), "before Vanilla Plus was changed");
        assert_eq!(said("delete-profile:test"), "before test was deleted");
        assert_eq!(said("config-init"), "config init", "one that nobody has put into words yet");
        assert!(mode_in_words("every-write", 40).contains("newest 40"));
    }
}
