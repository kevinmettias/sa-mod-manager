//! The texts that came with a mod, and what they say it does not go with.

use eframe::egui;
use super::super::super::state::ModConfigItem;
use super::super::super::window::ManagerWindow;
use super::super::icons::Icon;
use super::super::mod_texts::mod_texts;
use super::super::page_parts::{titled_card, told};

impl ManagerWindow
{
    pub(super) fn mod_details_readme_tab(&mut self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        let conflicts = &item.config.readme_conflicts;
        if !conflicts.is_empty()
        {
            titled_card(ui, Icon::Warning, "What it does not go with", |ui| {
                told(ui, "These are the words of its author. Before a start you are warned when another mod that is on has such a name.");
                for conflict in conflicts
                {
                    ui.add(egui::Label::new(&conflict.text).wrap()).on_hover_text(&conflict.evidence);
                }
            });
        }
        let Some(details) = &self.mod_info else
        {
            return;
        };
        let texts: Vec<(&str, &str)> = details.readmes.iter().map(|(path, text)| return (path.as_str(), text.as_str())).collect();
        mod_texts(ui, &texts);
    }
}
