//! The top toolbar: profile, run target, game folder and the game-instance selector.

use eframe::egui;
use super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::{UI_TINY_GAP, PROFILE_COMBO_WIDTH, load_instances, discover_install_at, Path};

pub(super) const NEW_PROFILE_FIELD_WIDTH: f32 = 110.0;

pub(super) const RUN_TARGET_COMBO_WIDTH: f32 = 200.0;

pub(super) const GAME_ROOT_FIELD_WIDTH: f32 = 340.0;

impl SanAndreasModUi
{
    /// The top toolbar: profile + run target on the first row (the things you
    /// reach for constantly), game folder + maintenance on the second.
    pub(in crate::ui) fn toolbar(&mut self, ui: &mut egui::Ui)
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
            // Target 0 is the current profile; target N is executable N - 1.
            let selected_label = self
                .selected_run_target
                .checked_sub(1)
                .and_then(|index| self.executables.get(index))
                .map_or_else(|| "▶ Play current profile".to_string(), |tool| tool.name.clone());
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
                        ui.selectable_value(&mut self.selected_run_target, index.saturating_add(1), name);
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
    pub(super) fn game_selector_row(&mut self, ui: &mut egui::Ui)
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
            let variant_options: Vec<(String, String)> = if let Some(install) = install
            {
                install
                    .variants
                    .iter()
                    .map(|variant| (variant.display_name.clone(), variant.id.clone()))
                    .collect()
            }
            else if let Some(external) =
                crate::game::GameContext::resolve(Path::new(&current_root)).external_install()
            {
                external
                    .variants
                    .iter()
                    .map(|variant| (variant.display_name.clone(), variant.id.clone()))
                    .collect()
            }
            else
            {
                Vec::new()
            };
            if !variant_options.is_empty()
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
                        for (display_name, id) in &variant_options
                        {
                            let selected = self.inputs.variant == *id;
                            let label = format!("{display_name} ({id})");
                            if ui.selectable_label(selected, label).clicked()
                            {
                                self.inputs.variant = id.clone();
                            }
                        }
                    });
            }
        });
    }
}
