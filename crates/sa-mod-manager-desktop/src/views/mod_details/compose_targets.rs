//! The files a mod brings to the profile, ticked to copy the command that makes
//! a mod of only those.

use eframe::egui::{self, Align, Layout};
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::{fold_card, text_field, told};
use super::{ANALYSIS_NOTES_MAX_HEIGHT, BTreeSet, compose_command_line};
use crate::theme;

const SKIP_WIDTH: f32 = 260.0;

impl ManagerWindow
{
    /// What is ticked is kept for the mod while the manager is open.
    pub(super) fn mod_details_compose_targets(ui: &mut egui::Ui, mod_id: &str, profile: &str, targets: &[String])
    {
        if targets.is_empty()
        {
            return;
        }
        let ticked_id = egui::Id::new(("mod_compose_selection", mod_id));
        let skipped_id = egui::Id::new(("mod_compose_skip", mod_id));
        let mut ticked: BTreeSet<String> = ui.data(|data| return data.get_temp(ticked_id)).unwrap_or_default();
        let mut skipped: String = ui.data(|data| return data.get_temp(skipped_id)).unwrap_or_default();
        fold_card(Icon::Copy, &hints::mods::TAKE_SOME, "Make a mod of your own from the files you tick").show(ui, |ui| {
            told(ui, "Tick files, then copy the command that puts them into a mod of their own.");
            egui::ScrollArea::vertical().id_salt("compose_targets").max_height(ANALYSIS_NOTES_MAX_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
                for target in targets
                {
                    ui.horizontal(|ui| {
                        let mut is_ticked = ticked.contains(target);
                        let tick = ui.checkbox(&mut is_ticked, egui::RichText::new(target).monospace().size(theme::SMALL_SIZE));
                        if tick.explained(hints::mods::TAKE_FILE.named(target)).changed()
                        {
                            if is_ticked { ticked.insert(target.clone()) } else { ticked.remove(target) };
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(ui, Icon::Copy, &hints::mods::COPY_PART).clicked()
                            {
                                ui.ctx().copy_text(format!("--take \"{target}\" --from {mod_id}"));
                            }
                        });
                    });
                }
            });
            ui.horizontal(|ui| {
                ui.label(theme::muted(ui, "Leave out")).explained(&hints::mods::LEAVE_OUT);
                let field = text_field(&mut skipped).desired_width(SKIP_WIDTH).hint_text("patterns, with commas between");
                ui.add(field).explained(&hints::mods::LEAVE_OUT);
            });
            ui.horizontal(|ui| {
                let chosen: Vec<String> = targets.iter().filter(|target| return ticked.contains(*target)).cloned().collect();
                let copy = ui.add_enabled_ui(!chosen.is_empty(), |ui| {
                    let text = format!("Copy the command for {}", chosen.len());
                    let why_not = if chosen.is_empty() { "No file is ticked" } else { "" };
                    return labeled_button(ui, Icon::Copy, &text, Weight::Plain).explained(hints::mods::COPY_COMMAND.named(&text).refused(why_not));
                });
                if copy.inner.clicked()
                {
                    let skips: Vec<String> = skipped.split(',').map(str::trim).filter(|skip| return !skip.is_empty()).map(str::to_string).collect();
                    ui.ctx().copy_text(compose_command_line(&chosen, mod_id, profile, &skips));
                }
                if !chosen.is_empty() && labeled_button(ui, Icon::Close, "Tick none", Weight::Plain).explained(&hints::mods::TICK_NONE).clicked()
                {
                    ticked.clear();
                }
            });
        });
        ui.data_mut(|data| {
            data.insert_temp(ticked_id, ticked);
            data.insert_temp(skipped_id, skipped);
        });
    }
}
