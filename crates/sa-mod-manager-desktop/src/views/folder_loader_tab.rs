//! The page of a game's loader with folder priorities: the number of every mod
//! folder in this profile, which of them are off, and what the loader wrote
//! when the game last ran.

use eframe::egui::{self, Align, Layout, vec2};
use std::collections::BTreeMap;
use super::cards::CARD_GAP;
use super::icons::{Icon, Weight, labeled_button};
use super::page_parts::{list_lines, page_head, titled_card, told};
use super::scan_findings::loader_warnings;
use super::super::window::ManagerWindow;
use super::switch::switch;
use crate::theme::{self, colors};

/// The priority that turns a folder off while its files stay installed.
const PRIORITY_OFF: i32 = 0;

const PRIORITY_DRAG_STEP: f64 = 0.25;

const LINE_HEIGHT: f32 = 36.0;
const SWITCH_SIZE: [f32; 2] = [32.0, 18.0];
const NUMBER_ROOM: f32 = 64.0;

/// One mod folder in the list.
struct FolderLine<'a>
{
    folder: &'a str,
    /// The mod that brought it, as people know it.
    name: &'a str,
    priority: i32,
    /// The user gave this number, not the order of the mods.
    is_pinned: bool,
}

/// What the user did to a line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LineChange
{
    /// Give it this number, whatever the order of the mods says. Zero is off.
    Pin(i32),
    /// Let it have the number that the order of the mods gives.
    FollowOrder,
}

/// The number as a field. While it is dragged or typed only the field changes,
/// so that the line does not move to its new place under the pointer.
fn priority_field(ui: &mut egui::Ui, line: &FolderLine<'_>, most: i32) -> Option<i32>
{
    let is_on = line.priority > PRIORITY_OFF;
    let kept = ui.id().with(("priority_in_change", line.folder));
    let in_change = ui.data(|data| return data.get_temp::<i32>(kept));
    let mut value = in_change.unwrap_or(line.priority);
    let ink = colors(ui);
    let hint = if line.is_pinned { "You gave this number. Drag it, or click and type" } else { "Given by the order of the mods. Drag it, or click and type, to give another" };
    let response = ui.push_id(("priority", line.folder), |ui| {
        if !is_on
        {
            ui.disable();
        }
        else if !line.is_pinned && in_change.is_none()
        {
            ui.visuals_mut().override_text_color = Some(ink.muted);
        }
        let number = egui::DragValue::new(&mut value).range(PRIORITY_OFF..=most.max(line.priority)).speed(PRIORITY_DRAG_STEP);
        return ui.add_sized([NUMBER_ROOM, 26.0], number).on_hover_text(hint);
    }).inner;
    if response.dragged() || response.has_focus()
    {
        if response.changed()
        {
            ui.data_mut(|data| data.insert_temp(kept, value));
        }
        return None;
    }
    if in_change.is_some()
    {
        ui.data_mut(|data| data.remove_temp::<i32>(kept));
    }
    let is_chosen = in_change.is_some() || response.changed();
    return Some(value).filter(|chosen| return is_chosen && *chosen != line.priority);
}

/// One mod folder with its switch, its number and its name.
fn folder_line(ui: &mut egui::Ui, line: &FolderLine<'_>, most: i32) -> Option<LineChange>
{
    let mut change = None;
    let is_on = line.priority > PRIORITY_OFF;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), LINE_HEIGHT), Layout::left_to_right(Align::Center), |ui| {
        let (place, _) = ui.allocate_exact_size(SWITCH_SIZE.into(), egui::Sense::hover());
        let is_switched = switch(ui, place, ui.id().with(("loader_folder", line.folder)), is_on, line.name).on_hover_text("Off keeps the files and does not load them").clicked();
        ui.add_space(4.0);
        change = priority_field(ui, line, most).map(LineChange::Pin);
        if is_switched
        {
            change = Some(if is_on { LineChange::Pin(PRIORITY_OFF) } else { LineChange::FollowOrder });
        }
        ui.add_space(4.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if line.is_pinned && is_on
                && labeled_button(ui, Icon::Undo, "Follow the order", Weight::Plain).on_hover_text("Take the number that the order of the mods gives").clicked()
            {
                change = Some(LineChange::FollowOrder);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| folder_name(ui, line, is_on));
        });
    });
    return change;
}

/// The mod, and the folder after it when that is called otherwise.
fn folder_name(ui: &mut egui::Ui, line: &FolderLine<'_>, is_on: bool)
{
    let colors = colors(ui);
    let font = |size: f32| return egui::FontId::proportional(size);
    let color = if is_on { colors.text } else { colors.muted };
    let mut words = egui::text::LayoutJob::default();
    words.append(line.name, 0.0, egui::TextFormat { font_id: font(theme::BODY_SIZE), color, ..Default::default() });
    if line.name != line.folder
    {
        words.append(line.folder, 8.0, egui::TextFormat { font_id: font(theme::SMALL_SIZE), color: colors.faint, ..Default::default() });
    }
    ui.add(egui::Label::new(words).truncate().selectable(false)).on_hover_text(line.folder);
}

impl ManagerWindow
{

    /// View, compare and edit the priority of every mod folder the loader reads
    /// for this profile, and turn folders on and off (priority 0). The numbers
    /// are those a run writes: by the order of the mods, and what the user gave
    /// instead, which is kept per profile. The files of the mods tell which of
    /// them have such a folder.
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
                    .on_hover_text(format!("Write these numbers into the active {loader_label} profile, for playing outside the manager"))
                    .clicked();
            }
        });
        if let Some(log) = &self.loader_log
        {
            loader_warnings(ui, log, loader_label);
        }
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
        let scale = crate::planning::LoaderRules::of_game(&self.game_root()).scale();
        let mut lines: Vec<FolderLine<'_>> = folders
            .iter()
            .map(|folder| {
                let given = self.priority_overrides.iter().find(|(existing, _)| return existing.eq_ignore_ascii_case(folder)).map(|(_, priority)| return *priority);
                let by_order = self.folder_priorities.as_ref().map_or(scale.default, |table| return table.for_folder(folder));
                return FolderLine {
                    folder,
                    name: names.get(folder.as_str()).copied().unwrap_or(folder),
                    priority: given.unwrap_or(by_order),
                    is_pinned: given.is_some(),
                };
            })
            .collect();
        // Highest priority (runtime winner) first, then by name.
        lines.sort_by(|left, right| return right.priority.cmp(&left.priority).then_with(|| return left.name.to_lowercase().cmp(&right.name.to_lowercase())));

        let mut change: Option<(String, LineChange)> = None;
        titled_card(ui, Icon::Sliders, "Mods by priority", |ui| {
            told(ui, "The numbers follow the order of the mods in the profile, except where a mod is known to belong after another. One that you change stays as you set it.");
            list_lines(ui, |ui| {
                for line in &lines
                {
                    if let Some(changed) = folder_line(ui, line, scale.limit)
                    {
                        change = Some((line.folder.to_string(), changed));
                    }
                }
            });
        });

        let numbers: BTreeMap<String, i32> = lines.iter().map(|line| return (line.folder.to_string(), line.priority)).collect();
        match change
        {
            Some((folder, LineChange::Pin(priority))) => self.set_folder_loader_priority(&folder, Some(priority)),
            Some((folder, LineChange::FollowOrder)) => self.set_folder_loader_priority(&folder, None),
            None => {}
        }
        if apply
        {
            self.apply_folder_loader_priorities(&numbers);
        }
    }
}
