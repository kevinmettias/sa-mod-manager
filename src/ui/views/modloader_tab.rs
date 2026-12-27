//! The tab of a game's priority loader: per-profile folder priorities and enable flags.

use eframe::egui;
use super::super::san_andreas_mod_ui::SanAndreasModUi;

/// The priority that turns a folder off while its files stay installed.
const PRIORITY_OFF: i32 = 0;

const PRIORITY_DRAG_STEP: f64 = 0.25;

const PRIORITY_GRID_COLUMNS: usize = 3;

pub(super) const GRID_MIN_COL_WIDTH: f32 = 64.0;


impl SanAndreasModUi
{

    /// View, compare and edit the priority of every mod folder the loader reads
    /// for this profile, and turn folders on and off (priority 0). Edits persist
    /// per profile and Apply writes them to the loader's config. Requires a
    /// content scan to know which mods have such a folder.
    pub(in crate::ui) fn modloader_panel(&mut self, ui: &mut egui::Ui)
    {
        let categories = self.content_categories();
        let loader_folders = categories.loader_folders();
        let loader_label = loader_folders.label();
        ui.heading(format!("{loader_label} priority"));
        ui.label(format!(
            "Order and compare {loader_label} mods for this profile. Higher priority wins file conflicts; priority 0 disables the mod in {loader_label} — its files stay installed. These override the load-order defaults and are applied automatically when you Play through the manager. Use Apply to also write them into your active {loader_label} profile for playing outside the manager."
        ));
        ui.separator();

        let Some(index) = &self.content.index else {
            ui.weak(format!("Run Analyze content (left panel) to list {loader_label} mods."));
            return;
        };
        let folders = loader_folders.mod_folders_of_files(index.entries.iter().map(|entry| return entry.target.as_str()));
        if folders.is_empty()
        {
            ui.label(format!("No {loader_label} mods found in this profile's content."));
            return;
        }

        let scale = crate::planning::LoaderRules::of_game(&self.game_root()).scale();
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
                    .unwrap_or(scale.default);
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
            .num_columns(PRIORITY_GRID_COLUMNS)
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
                             installed)"
                        ))
                        .changed()
                    {
                        set_priority = Some((
                            folder.clone(),
                            if enabled
                            {
                                scale.default
                            }
                            else
                            {
                                PRIORITY_OFF
                            },
                        ));
                    }
                    let mut value = *priority;
                    let response = ui.add_enabled(
                        *priority > 0,
                        egui::DragValue::new(&mut value)
                            .range(PRIORITY_OFF..=scale.limit)
                            .speed(PRIORITY_DRAG_STEP),
                    );
                    if response.changed()
                    {
                        set_priority = Some((
                            folder.clone(),
                            value.clamp(PRIORITY_OFF, scale.limit),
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
