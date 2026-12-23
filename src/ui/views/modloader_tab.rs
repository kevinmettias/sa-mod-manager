//! The ModLoader tab: per-profile ModLoader priorities and enable flags.

use eframe::egui;
use super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{ContentCategory, ContentViewerKind};

pub(super) const MODLOADER_DEFAULT_PRIORITY: i32 = 50;

pub(super) const MODLOADER_MIN_PRIORITY: i32 = 0;

pub(super) const MODLOADER_MAX_PRIORITY: i32 = 100;

pub(super) const MODLOADER_PRIORITY_STEP: f64 = 0.25;

pub(super) const MODLOADER_GRID_COLUMNS: usize = 3;

pub(super) const GRID_MIN_COL_WIDTH: f32 = 64.0;

/// The ModLoader mod folder a materialized target belongs to: the segment right
/// after a `modloader` segment, when there is a path component beneath it (so a
/// loose file at `modloader/` isn't mistaken for a mod folder). Reserved
/// dot-folders (`.data`, …) yield `None`.
pub(super) fn modloader_folder_of(target: &str) -> Option<String>
{
    let mut segments = target.split('/');
    while let Some(segment) = segments.next()
    {
        if crate::constants::is_loader_folder_word(segment)
        {
            let folder = segments.next()?;
            if folder.starts_with('.')
            {
                return None;
            }
            segments.next()?; // require a component beneath the folder
            return Some(folder.to_string());
        }
    }
    return None;
}

impl SanAndreasModUi
{

    /// View, compare and edit every ModLoader mod's priority for this profile,
    /// and enable/disable them within ModLoader (priority 0). Edits persist per
    /// profile and are written to modloader.ini via Apply. Requires a content
    /// scan to know which mods are ModLoader mods.
    pub(in crate::ui) fn modloader_panel(&mut self, ui: &mut egui::Ui)
    {
        let loader_label = ContentCategory::for_viewer(ContentViewerKind::LoaderFolders)
            .map(|category| return category.label())
            .unwrap_or_else(|| return "Loader".to_string());
        ui.heading(format!("{loader_label} priority"));
        ui.label(format!(
            "Order and compare {loader_label} mods for this profile. Higher priority wins file conflicts; priority 0 disables the mod in {loader_label} — its files stay installed and it still shows in the in-game Mod Configuration menu. These override the load-order defaults and are applied automatically when you Play through the manager. Use Apply to also write them into your active {loader_label} profile for playing outside the manager."
        ));
        ui.separator();

        let Some(index) = &self.content.index else {
            ui.weak(format!("Run Analyze content (left panel) to list {loader_label} mods."));
            return;
        };
        let mut folders: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for entry in &index.entries
        {
            if entry.category.groups_by_loader_folder()
            {
                if let Some(folder) = modloader_folder_of(&entry.target)
                {
                    folders.insert(folder);
                }
            }
        }
        if folders.is_empty()
        {
            ui.label(format!("No {loader_label} mods found in this profile's content."));
            return;
        }

        let priorities = self.modloader_priorities.as_ref();
        let mut rows: Vec<(String, i32)> = folders
            .iter()
            .map(|folder| {
                let priority = self
                    .modloader_overrides
                    .iter()
                    .find(|(existing, _)| existing.eq_ignore_ascii_case(folder))
                    .map(|(_, priority)| *priority)
                    .or_else(|| priorities.map(|table| table.for_folder(folder)))
                    .unwrap_or(MODLOADER_DEFAULT_PRIORITY);
                (folder.clone(), priority)
            })
            .collect();
        // Highest priority (runtime winner) first, then by name.
        rows.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));

        let mut set_priority: Option<(String, i32)> = None;
        let mut apply = false;
        ui.horizontal(|ui| {
            if ui
                .button(format!("Apply {loader_label} priorities"))
                .on_hover_text(format!("Write these priorities into the active {loader_label} profile"))
                .clicked()
            {
                apply = true;
            }
            let overrides = self.modloader_overrides.len();
            if overrides > 0
            {
                ui.weak(format!("{overrides} override(s) set for this profile"));
            }
        });
        ui.separator();

        egui::Grid::new("loader_priority_grid")
            .striped(true)
            .num_columns(MODLOADER_GRID_COLUMNS)
            .min_col_width(GRID_MIN_COL_WIDTH)
            .show(ui, |ui| {
                ui.strong("On");
                ui.strong("Priority");
                ui.strong(format!("{loader_label} folder"));
                ui.end_row();
                for (folder, priority) in &rows
                {
                    let mut enabled = *priority > 0;
                    if ui
                        .checkbox(&mut enabled, "")
                        .on_hover_text(format!(
                            "Enabled in {loader_label} — uncheck to set priority 0 (disabled, but still \
                             installed and shown in the in-game menu)"
                        ))
                        .changed()
                    {
                        set_priority = Some((
                            folder.clone(),
                            if enabled
                            {
                                MODLOADER_DEFAULT_PRIORITY
                            }
                            else
                            {
                                MODLOADER_MIN_PRIORITY
                            },
                        ));
                    }
                    let mut value = *priority;
                    let response = ui.add_enabled(
                        *priority > 0,
                        egui::DragValue::new(&mut value)
                            .range(MODLOADER_MIN_PRIORITY..=MODLOADER_MAX_PRIORITY)
                            .speed(MODLOADER_PRIORITY_STEP),
                    );
                    if response.changed()
                    {
                        set_priority = Some((
                            folder.clone(),
                            value.clamp(MODLOADER_MIN_PRIORITY, MODLOADER_MAX_PRIORITY),
                        ));
                    }
                    ui.label(folder);
                    ui.end_row();
                }
            });

        if let Some((folder, priority)) = set_priority
        {
            self.set_modloader_priority(&folder, priority);
        }
        if apply
        {
            self.apply_modloader_priorities();
        }
    }
}
