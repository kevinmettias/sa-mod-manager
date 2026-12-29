//! The Versions of a mod that were kept, newest first, and the way back to one.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::moments::ago;
use super::super::page_parts::{ListLine, counted, list_lines, titled_card, told};
use super::{human_bytes, local_datetime};
use crate::theme::colors;

impl ManagerWindow
{
    /// Going back keeps the version of now first, so that can be taken back too.
    pub(super) fn mod_details_versions_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let versions = self.mod_info.as_ref().and_then(|details| return details.versions.as_ref());
        let is_busy = self.is_busy();
        let mut wanted: Option<String> = None;
        titled_card(ui, Icon::Clock, &hints::mods::EARLIER, |ui| {
            let Some(versions) = versions else
            {
                ui.spinner();
                return;
            };
            if versions.is_empty()
            {
                told(ui, "None yet. Before an update replaces the files of this mod, they are kept here, so that you can go back to them.");
                return;
            }
            told(ui, "Going back to one keeps the files of now as a version too.");
            list_lines(ui, |ui| {
                for version in versions.iter().rev()
                {
                    let title = version.release_version.as_ref().map_or_else(|| return "A version without a number".to_string(), |number| return format!("Version {number}"));
                    let about = format!("Kept {} {}  ·  {}, {}", ago(version.captured_unix), occasion(&version.reason), counted(version.files, "file", "files"), human_bytes(version.bytes));
                    let line = ListLine { icon: Icon::Clock, color: colors(ui).muted, title: &title, told: &about, is_chosen: false };
                    let response = line.show(ui, |ui| {
                        let why_not = if is_busy { "The manager is still busy with something else" } else { "" };
                        let button = ui.add_enabled_ui(!is_busy, |ui| {
                            return labeled_button(ui, Icon::Reload, "Go back to it", Weight::Plain).explained(hints::mods::GO_BACK.refused(why_not));
                        });
                        if button.inner.clicked()
                        {
                            wanted = Some(version.key.clone());
                        }
                    });
                    let now = format!("{}, stored as {}", local_datetime(version.captured_unix), version.key);
                    response.explained(hints::mods::KEPT_VERSION.named(&title).now(now));
                }
            });
        });
        if let Some(key) = wanted
        {
            self.request_rollback_mod(id, &key);
        }
    }
}

/// What the files were kept before.
fn occasion(reason: &str) -> String
{
    return match reason.strip_prefix("pre-")
    {
        Some("import") => "before it was imported again".to_string(),
        Some("rollback") => "before going back".to_string(),
        Some(event) => format!("before the {event}"),
        None => format!("({reason})"),
    };
}
