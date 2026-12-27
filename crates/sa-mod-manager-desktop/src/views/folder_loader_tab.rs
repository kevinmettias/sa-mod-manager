//! The tab of a game's priority loader: per-profile folder priorities and enable flags.

use eframe::egui::{self, vec2};
use std::collections::BTreeMap;
use super::cards::CARD_GAP;
use super::icons::{Icon, Weight, labeled_button};
use super::page_parts::{list_lines, page_head, titled_card, told};
use super::super::window::ManagerWindow;
use super::switch::switch;
use crate::theme::{self, colors};

/// The priority that turns a folder off while its files stay installed.
const PRIORITY_OFF: i32 = 0;

const PRIORITY_DRAG_STEP: f64 = 0.25;

const LINE_HEIGHT: f32 = 36.0;
const SWITCH_SIZE: [f32; 2] = [32.0, 18.0];
const NUMBER_ROOM: f32 = 64.0;

/// One mod folder with its switch and its priority. Gives the priority it was
/// changed to: off is a priority of its own.
fn priority_line(ui: &mut egui::Ui, [folder, name]: [&str; 2], priority: i32, [usual, most]: [i32; 2]) -> Option<i32>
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
        let mut words = egui::text::LayoutJob::default();
        let font = |size: f32| return egui::FontId::proportional(size);
        words.append(name, 0.0, egui::TextFormat { font_id: font(theme::BODY_SIZE), color, ..Default::default() });
        if name != folder
        {
            words.append(folder, 8.0, egui::TextFormat { font_id: font(theme::SMALL_SIZE), color: colors(ui).faint, ..Default::default() });
        }
        ui.add(egui::Label::new(words).truncate().selectable(false)).on_hover_text(folder);
    });
    return changed;
}

impl ManagerWindow
{

    /// View, compare and edit the priority of every mod folder the loader reads
    /// for this profile, and turn folders on and off (priority 0). Edits persist
    /// per profile and Apply writes them to the loader's config. The files of the
    /// mods tell which of them have such a folder.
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
            self.not_read_card(ui);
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
        // The folder is what the loader knows; the mod it came with is what people do.
        let mut names: BTreeMap<&str, &str> = BTreeMap::new();
        for entry in &index.entries
        {
            if let Some(folder) = loader_folders.folder_of_file(&entry.target)
                && let Some(name) = self.content.names.get(entry.winner())
            {
                names.entry(folder).or_insert(name);
            }
        }
        // Highest priority (runtime winner) first, then by name.
        let name_of = |folder: &str| return names.get(folder).copied().unwrap_or(folder).to_lowercase();
        rows.sort_by(|left, right| return right.1.cmp(&left.1).then_with(|| return name_of(&left.0).cmp(&name_of(&right.0))));

        let mut set_priority: Option<(String, i32)> = None;
        let overrides = self.priority_overrides.len();
        if overrides > 0
        {
            told(ui, &format!("{overrides} changed for this profile; the others follow the order of the list."));
        }
        titled_card(ui, Icon::Sliders, "Mods by priority", |ui| {
            list_lines(ui, |ui| {
                for (folder, priority) in &rows
                {
                    let name = names.get(folder.as_str()).copied().unwrap_or(folder);
                    if let Some(changed) = priority_line(ui, [folder, name], *priority, [scale.default, scale.limit])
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
