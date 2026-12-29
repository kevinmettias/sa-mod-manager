//! Where the files of a mod go, which parts of it are a choice, and what its
//! author says about the order.

use eframe::egui;
use super::super::super::state::ModConfigItem;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::Icon;
use super::super::page_parts::{fold_card, titled_card, told};
use super::{ReadmeOrderEntry, option_tree_lines};
use crate::theme;

impl ManagerWindow
{
    pub(super) fn mod_details_roots_tab(&mut self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        titled_card(ui, Icon::Game, &hints::mods::INTO_THE_GAME, |ui| {
            told(ui, "The folders and files of the mod, and where each goes. A change is used from the next start on.");
            self.install_locations(ui, item);
        });
        order_card(ui, &item.config.readme_order);
        let options = &item.config.available_options;
        if !options.is_empty()
        {
            let count = if options.len() == 1 { "1 part".to_string() } else { format!("{} parts", options.len()) };
            let about = format!("{count} its author leaves to you. They are used only when they are chosen at the import");
            fold_card(Icon::Content, &hints::mods::PARTS_TO_CHOOSE, &about).show(ui, |ui| {
                for line in option_tree_lines(options)
                {
                    ui.add(egui::Label::new(egui::RichText::new(line).monospace().size(theme::SMALL_SIZE)).wrap());
                }
            });
        }
        let targets = self.mod_info.as_ref().map(|details| return details.compose_targets.as_slice()).unwrap_or_default();
        Self::mod_details_compose_targets(ui, &item.config.id, &self.selected_profile, targets);
    }
}

/// The order its texts ask for. The sorting of the profile follows it.
fn order_card(ui: &mut egui::Ui, order: &[ReadmeOrderEntry])
{
    if order.is_empty()
    {
        return;
    }
    titled_card(ui, Icon::Route, &hints::mods::ASKED_ORDER, |ui| {
        for entry in order
        {
            ui.add(egui::Label::new(format!("Load it {} {}", entry.kind, entry.target)).wrap()).explained(hints::mods::IN_ITS_TEXTS.now(&entry.evidence));
        }
    });
}
