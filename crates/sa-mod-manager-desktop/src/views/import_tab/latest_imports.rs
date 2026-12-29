//! What stands beside the lists while no package is looked at: the mods that came in last.

use eframe::egui;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::moments::ago;
use super::super::page_parts::{ListLine, list_lines, nothing_here, titled_card, told};
use super::super::scroll_fade::show_faded;
use crate::theme::colors;
use crate::window::ManagerWindow;

const MOST_IMPORTS: usize = 14;

impl ManagerWindow
{
    pub(super) fn latest_imports(&mut self, ui: &mut egui::Ui)
    {
        let mut latest: Vec<(u64, String)> = self
            .state
            .mods
            .iter()
            .filter_map(|item| {
                let id = &item.config.id;
                let imported = self.telemetry.recent_events.iter().filter(|event| return event.kind == "import" && event.title == *id);
                return imported.map(|event| return event.created_unix).max().map(|at| return (at, id.clone()));
            })
            .collect();
        latest.sort_by(|one, other| return other.cmp(one));
        if latest.is_empty()
        {
            nothing_here(ui, "Nothing to look at yet", "Drop a mod on the left. What it brings into the game stands here before anything is written.");
            return;
        }
        let mut opened = None;
        show_faded(ui, egui::ScrollArea::vertical().id_salt("latest_imports").auto_shrink(false), |ui| {
            titled_card(ui, Icon::Clock, &hints::import::IMPORTED_LAST, |ui| {
                told(ui, "Click a package at the left, and what it brings into the game stands here instead, before anything is written.");
                ui.add_space(2.0);
                list_lines(ui, |ui| {
                    for (at, id) in latest.iter().take(MOST_IMPORTS)
                    {
                        let display = self.mod_display(id);
                        let is_on = self.is_mod_on(id);
                        let colors = colors(ui);
                        let (color, state) = match is_on
                        {
                            Some(true) => (colors.done, "on"),
                            Some(false) => (colors.faint, "off"),
                            None => (colors.faint, "only in the library"),
                        };
                        let about = format!("{}  \u{b7}  {state}", ago(*at));
                        let line = ListLine { icon: Icon::Library, color, title: &display.title, told: &about, is_chosen: false };
                        let shown = line.show(ui, |ui| {
                            if labeled_button(ui, Icon::Text, "Details", Weight::Plain).explained(&hints::import::DETAILS).clicked()
                            {
                                opened = Some(id.clone());
                            }
                        });
                        shown.explained(hints::import::IMPORTED_MOD.named(&display.title).now(&about));
                    }
                });
            });
        });
        if let Some(id) = opened
        {
            self.open_mod_details(&id);
        }
    }
}
