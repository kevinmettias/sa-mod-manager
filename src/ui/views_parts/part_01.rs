use crate::prelude::*;
use crate::ui::actions::{ContentFocus, ModCategoryToggle, ProfileRootTargetEdit, ProfileRootToggle};
use crate::workspace::ProfileRootEnabledState;
use eframe::egui;

use super::san_andreas_mod_ui::{
    LaunchSaveSet, ModDetailsTab, ModStatusFilter, ModTelemetry, PendingRunStatus, ROW_HEIGHT,
    ReadmeProposal, ReadmeProposalState, SanAndreasModUi, TelemetryEvent,
};
use super::state::{ModConfigItem, UiTab};
use super::widgets::{infrastructure_grid, selected_profile_entries, should_add_mod_to_profile};
const UI_TINY_GAP: f32 = 2.0;
const UI_SMALL_GAP: f32 = 4.0;
const PROFILE_COMBO_WIDTH: f32 = 160.0;
const NEW_PROFILE_FIELD_WIDTH: f32 = 110.0;
const RUN_TARGET_COMBO_WIDTH: f32 = 200.0;
const GAME_ROOT_FIELD_WIDTH: f32 = 340.0;
const RUNNING_STATUS_RED: u8 = 120;
const RUNNING_STATUS_GREEN: u8 = 190;
const RUNNING_STATUS_BLUE: u8 = 120;
const ANALYSIS_NOTES_MAX_HEIGHT: f32 = 160.0;
/// How many keyed override lines the Conflicts tab previews for one file.
const MOD_CONFLICT_PREVIEW_PAIRS: usize = 40;
const PATCH_OPERATIONS: [&str; 6] = [
    "set-key",
    "remove-key",
    "replace-line",
    "remove-line",
    "insert-after",
    "append-line",
];
const DETAILS_PANEL_MAX_HEIGHT: f32 = 360.0;
const DETAIL_ROW_GAP: f32 = 8.0;
const COMPACT_FIELD_WIDTH: f32 = 140.0;
const MEDIUM_FIELD_WIDTH: f32 = 160.0;
const WIDE_FIELD_WIDTH: f32 = 260.0;
const TOOL_PATH_FIELD_WIDTH: f32 = 320.0;
const MOD_ROW_DRAG_SPEED: f64 = 0.1;
const MODLOADER_DEFAULT_PRIORITY: i32 = 50;
const MODLOADER_MIN_PRIORITY: i32 = 0;
const MODLOADER_MAX_PRIORITY: i32 = 100;
const MODLOADER_PRIORITY_STEP: f64 = 0.25;
const MODLOADER_GRID_COLUMNS: usize = 3;
const GRID_MIN_COL_WIDTH: f32 = 64.0;
const OVERWRITE_PANEL_MAX_HEIGHT: f32 = 200.0;
const OVERWRITE_VISIBLE_FILE_LIMIT: usize = 2000;
const PENDING_RUN_GRID_MIN_COL_WIDTH: f32 = 88.0;
const TELEMETRY_FILTER_WIDTH: f32 = 240.0;
const TELEMETRY_GRID_MIN_COL_WIDTH: f32 = 48.0;
const TELEMETRY_VISIBLE_EVENT_LIMIT: usize = 50;
const TELEMETRY_TITLE_CLIP: usize = 40;
const TELEMETRY_DETAIL_CLIP: usize = 72;
const MAX_LOG_PREVIEW_BYTES: usize = 5000;
const MOD_CONFIG_PANEL_WIDTH: f32 = 440.0;
const MOD_CONFIG_PANEL_HEIGHT: f32 = 560.0;
const ERROR_BANNER_RED: u8 = 200;
const ERROR_BANNER_GREEN: u8 = 64;
const ERROR_BANNER_BLUE: u8 = 64;
const CONFIRM_MODAL_MAX_WIDTH: f32 = 360.0;
const SUMMARY_TILE_MIN_WIDTH: f32 = 136.0;
const WORKFLOW_GRID_MIN_COL_WIDTH: f32 = 120.0;
const LAUNCH_ARGS_FIELD_WIDTH: f32 = 360.0;
const COMPARE_COMBO_WIDTH: f32 = 180.0;
const COMPARE_REPORT_HEIGHT: f32 = 360.0;
const MOD_ROW_NAME_RESERVED_WIDTH: f32 = 205.0;
const MOD_ROW_NAME_MIN_WIDTH: f32 = 140.0;
const MOD_THUMBNAIL_W: f32 = 38.0;
const MOD_THUMBNAIL_IMAGE: f32 = 28.0;
const MODLOADER_BADGE_RED: u8 = 90;
const MODLOADER_BADGE_GREEN: u8 = 150;
const MODLOADER_BADGE_BLUE: u8 = 220;
const ASI_BADGE_RED: u8 = 220;
const ASI_BADGE_GREEN: u8 = 140;
const ASI_BADGE_BLUE: u8 = 60;
const ROOT_OVERRIDE_TARGET_WIDTH: f32 = 180.0;
const CARD_VERTICAL_GAP: f32 = 6.0;
const DROP_TARGET_STROKE_WIDTH: f32 = 2.0;
const SEPARATOR_EDIT_WIDTH: f32 = 220.0;
const CONTENT_GRID_COLUMNS: usize = 4;
const CONTENT_GRID_MIN_COL_WIDTH: f32 = 90.0;
const DEFAULT_OPEN_GROUP_LIMIT: usize = 8;
const LOG_PREVIEW_GRID_MIN_COL_WIDTH: f32 = 60.0;
const MOD_COLOR_SWATCH_WIDTH: f32 = 22.0;
const MOD_COLOR_SWATCH_HEIGHT: f32 = 18.0;
const IMPORT_PATH_FIELD_WIDTH: f32 = 470.0;
const PERCENT_SCALE: f32 = 100.0;
const CATEGORY_INPUT_WIDTH: f32 = 160.0;
const NOTE_EDITOR_ROWS: usize = 4;
const README_EVIDENCE_CLIP: usize = 100;
impl SanAndreasModUi
{
    /// The top toolbar: profile + run target on the first row (the things you
    /// reach for constantly), game folder + maintenance on the second.
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui)
    {
        ui.add_space(UI_TINY_GAP);
        ui.horizontal_wrapped(|ui| {
            ui.strong("SA Mod Manager");
            ui.separator();

            ui.label("Profile");
            let mut changed_profile = false;
            let selected_label = self.profile_label(&self.selected_profile);
            let choices: Vec<(String, String, Option<String>)> = self
                .state
                .profiles
                .iter()
                .map(|profile| {
                    (
                        profile.clone(),
                        self.profile_choice_label(profile),
                        self.profile_description(profile).map(str::to_string),
                    )
                })
                .collect();
            egui::ComboBox::from_id_salt("toolbar_profile")
                .selected_text(selected_label)
                .width(PROFILE_COMBO_WIDTH)
                .show_ui(ui, |ui| {
                    for (profile, label, description) in choices
                    {
                        let response =
                            ui.selectable_value(&mut self.selected_profile, profile, label);
                        if response.changed()
                        {
                            changed_profile = true;
                        }
                        if let Some(description) = description
                        {
                            response.on_hover_text(description);
                        }
                    }
                });
            if changed_profile
            {
                self.refresh();
            }
            if ui
                .button("Reload")
                .on_hover_text("Reload the profile list and the selected profile from disk")
                .clicked()
            {
                self.refresh();
            }
            ui.add_sized(
                [NEW_PROFILE_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.profiles.new).hint_text("new profile"),
            );
            if ui.button("New").clicked()
            {
                self.create_profile();
            }

            ui.separator();

            // Run target (MO2's run dropdown), always at hand in the toolbar.
            let selected_label = if self.selected_run_target == 0 {
                "▶ Play current profile".to_string()
            } else {
                self.executables
                    .get(self.selected_run_target - 1)
                    .map(|tool| tool.name.clone())
                    .unwrap_or_else(|| "▶ Play current profile".to_string())
            };
            let tool_names: Vec<String> = self
                .executables
                .iter()
                .map(|tool| tool.name.clone())
                .collect();
            egui::ComboBox::from_id_salt("toolbar_run_target")
                .selected_text(selected_label)
                .width(RUN_TARGET_COMBO_WIDTH)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.selected_run_target, 0, "▶ Play current profile");
                    for (index, name) in tool_names.iter().enumerate()
                    {
                        ui.selectable_value(&mut self.selected_run_target, index + 1, name);
                    }
                });
            let idle = !self.is_busy();
            let plays_through_steam =
                self.selected_run_target == 0 && self.steam_handoff.is_some();
            let (run_label, run_hover) = if plays_through_steam {
                (
                    "Play through Steam ▶",
                    "Make this profile active, close the manager, and let Steam launch it",
                )
            } else if self.selected_run_target == 0 {
                ("Run ▶", "Launch the selected run target")
            } else {
                ("Run tool ▶", "Launch the selected run target")
            };
            if ui
                .add_enabled(idle, egui::Button::new(run_label))
                .on_hover_text(run_hover)
                .on_disabled_hover_text("A background task is running")
                .clicked()
            {
                self.run_selected_target(ui.ctx());
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Game");
            ui.add_sized(
                [GAME_ROOT_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.game_root),
            );
            if ui
                .button("Browse…")
                .on_hover_text("Pick the GTA San Andreas folder")
                .clicked()
            {
                self.browse_game_folder();
            }
            if ui
                .button("Reload")
                .on_hover_text("Re-read manager state from disk (Ctrl+R)")
                .clicked()
            {
                self.refresh();
            }
            if ui
                .button("Initialize")
                .on_hover_text("Create the .sa-mod-manager state folders in the game directory")
                .clicked()
            {
                self.initialize_state();
            }
            let theme_label = if self.dark_mode { "Light" } else { "Dark" };
            if ui
                .button(theme_label)
                .on_hover_text("Switch between light and dark appearance")
                .clicked()
            {
                self.dark_mode = !self.dark_mode;
            }
            if let Some(summary) = self.pending_cleanup_summary()
            {
                ui.separator();
                let warn = ui.visuals().warn_fg_color;
                ui.colored_label(warn, summary);
                if ui.button("Clean finished").clicked()
                {
                    self.request_cleanup_finished();
                }
            }
        });
        self.game_selector_row(ui);
    }
}

impl SanAndreasModUi
{
    /// Registered game instances and the launch variant for the current install.
    /// Selecting an instance switches the manager's game folder in one click.
    fn game_selector_row(&mut self, ui: &mut egui::Ui)
    {
        let current_root = self.inputs.game_root.trim().to_string();
        ui.horizontal_wrapped(|ui| {
            ui.label("Instance");
            let selected_label = load_instances()
                .into_iter()
                .find(|instance| instance.root == current_root)
                .map(|instance| instance.display_name)
                .unwrap_or_else(|| "Choose registered install".to_string());
            egui::ComboBox::from_id_salt("game-instance")
                .selected_text(selected_label)
                .show_ui(ui, |ui| {
                    let instances = load_instances();
                    if instances.is_empty()
                    {
                        ui.weak("No registered instances; run `games --register`");
                    }
                    for instance in instances
                    {
                        let selected = instance.root == current_root;
                        let label = format!("{}  ({})", instance.display_name, instance.root);
                        if ui.selectable_label(selected, label).clicked()
                        {
                            self.inputs.game_root = instance.root.clone();
                            self.inputs.variant.clear();
                            self.refresh();
                        }
                    }
                });

            let install = discover_install_at(Path::new(&current_root));
            if let Some(install) = install
            {
                ui.label("Variant");
                let selected_variant = if self.inputs.variant.is_empty()
                {
                    "Install default".to_string()
                }
                else
                {
                    self.inputs.variant.clone()
                };
                egui::ComboBox::from_id_salt("game-variant")
                    .selected_text(selected_variant)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(self.inputs.variant.is_empty(), "Install default")
                            .clicked()
                        {
                            self.inputs.variant.clear();
                        }
                        for variant in &install.variants
                        {
                            let selected = self.inputs.variant == variant.id;
                            let label = format!("{} ({})", variant.display_name, variant.id);
                            if ui.selectable_label(selected, label).clicked()
                            {
                                self.inputs.variant = variant.id.clone();
                            }
                        }
                    });
            }
        });
    }
}

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
