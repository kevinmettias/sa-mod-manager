//! The tab of a game's priority loader: per-profile folder priorities and enable flags.

use eframe::egui::{self, vec2};
use super::cards::CARD_GAP;
use super::icons::{Icon, Weight, labeled_button};
use super::page_parts::{list_lines, page_head, titled_card, told};
use super::super::window::ManagerWindow;
use super::switch::switch;
use crate::theme::colors;

/// The priority that turns a folder off while its files stay installed.
const PRIORITY_OFF: i32 = 0;

const PRIORITY_DRAG_STEP: f64 = 0.25;

const LINE_HEIGHT: f32 = 36.0;
const SWITCH_SIZE: [f32; 2] = [32.0, 18.0];
const NUMBER_ROOM: f32 = 64.0;

/// One mod folder with its switch and its priority. Gives the priority it was
/// changed to: off is a priority of its own.
fn priority_line(ui: &mut egui::Ui, folder: &str, priority: i32, [usual, most]: [i32; 2]) -> Option<i32>
{
    let mut changed = None;
    let is_on = priority > PRIORITY_OFF;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), LINE_HEIGHT), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        let (place, _) = ui.allocate_exact_size(SWITCH_SIZE.into(), egui::Sense::hover());
        if switch(ui, place, ui.id().with(("loader_folder", folder)), is_on, folder).on_hover_text("Off keeps the files and does not load them").clicked()
        {
            changed = Some(if is_on { PRIORITY_OFF } else { usual });
        }
        ui.add_space(4.0);
        let mut value = priority;
        ui.scope(|ui| {
            if !is_on
            {
                ui.disable();
            }
            let number = egui::DragValue::new(&mut value).range(PRIORITY_OFF..=most).speed(PRIORITY_DRAG_STEP);
            if ui.add_sized([NUMBER_ROOM, 26.0], number).on_hover_text("Drag, or click and type").changed()
            {
                changed = Some(value.clamp(PRIORITY_OFF, most));
            }
        });
        ui.add_space(4.0);
        let color = if is_on { colors(ui).text } else { colors(ui).faint };
        ui.add(egui::Label::new(egui::RichText::new(folder).color(color)).truncate());
    });
    return changed;
}

impl ManagerWindow
{

    /// View, compare and edit the priority of every mod folder the loader reads
    /// for this profile, and turn folders on and off (priority 0). Edits persist
    /// per profile and Apply writes them to the loader's config. Requires a
    /// content scan to know which mods have such a folder.
    pub(crate) fn folder_loader_panel(&mut self, ui: &mut egui::Ui)
    {
        let categories = self.content_categories();
        let loader_folders = categories.loader_folders();
        let loader_label = loader_folders.label();
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        let is_scanned = self.content.index.is_some();
        let mut apply = false;
        page_head(ui, &format!("{loader_label} priority"), "The higher number wins where two mods bring the same file", |ui| {
            if is_scanned
            {
                apply = labeled_button(ui, Icon::Check, "Apply", Weight::Main)
                    .on_hover_text(format!("Write these priorities into the active {loader_label} profile, for playing outside the manager"))
                    .clicked();
            }
        });
        told(ui, &format!(
            "Used by itself when you play through the manager. A mod that is off is not loaded by {loader_label}, and its files stay installed."
        ));
        if !is_scanned
        {
            titled_card(ui, Icon::Loader, "Not scanned yet", |ui| {
                told(ui, &format!("A scan reads the files of every enabled mod to find the ones {loader_label} loads."));
                if labeled_button(ui, Icon::Search, "Scan", Weight::Main).clicked()
                {
                    self.rescan_content();
                }
            });
        }
        let Some(index) = &self.content.index else
        {
            return;
        };
        let folders = loader_folders.mod_folders_of_files(index.entries.iter().map(|entry| return entry.target.as_str()));
        if folders.is_empty()
        {
            told(ui, &format!("No enabled mod of this profile is loaded by {loader_label}."));
            return;
        }

        let scale = crate::planning::LoaderRules::of_game(&self.game_root()).scale();
        let priorities = self.folder_priorities.as_ref();
        let mut rows: Vec<(String, i32)> = folders
            .iter()
            .map(|folder| {
                let priority = self
                    .priority_overrides
                    .iter()
                    .find(|(existing, _)| existing.eq_ignore_ascii_case(folder))
                    .map(|(_, priority)| *priority)
                    .or_else(|| priorities.map(|table| table.for_folder(folder)))
                    .unwrap_or(scale.default);
                (folder.clone(), priority)
            })
            .collect();
        // Highest priority (runtime winner) first, then by name.
        rows.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));

        let mut set_priority: Option<(String, i32)> = None;
        let overrides = self.priority_overrides.len();
        if overrides > 0
        {
            told(ui, &format!("{overrides} changed for this profile; the others follow the order of the list."));
        }
        titled_card(ui, Icon::Loader, "Mods by priority", |ui| {
            list_lines(ui, |ui| {
                for (folder, priority) in &rows
                {
                    if let Some(changed) = priority_line(ui, folder, *priority, [scale.default, scale.limit])
                    {
                        set_priority = Some((folder.clone(), changed));
                    }
                }
            });
        });

        if let Some((folder, priority)) = set_priority
        {
            self.set_folder_loader_priority(&folder, priority);
        }
        if apply
        {
            self.apply_folder_loader_priorities();
        }
    }
}
