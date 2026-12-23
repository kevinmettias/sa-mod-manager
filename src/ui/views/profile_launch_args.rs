//! The profile's launch arguments, launcher and bound variant editor.

use eframe::egui;
use super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::{LAUNCH_ARGS_FIELD_WIDTH, OnlinePolicy, is_profile_online_risk_acknowledged};

impl SanAndreasModUi
{
    /// Editor for the profile's launch arguments (space-separated), launcher,
    /// and bound variant, mirroring the CLI `profile-args`, `profile-launcher`
    /// and `profile-variant` verbs.
    pub(super) fn profile_launch_args_panel(&mut self, ui: &mut egui::Ui)
    {
        let saved_args = self
            .state
            .selected_profile
            .as_ref()
            .map(|profile| profile.launch_args.join(" "))
            .unwrap_or_default();
        let saved_launcher = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.launch_executable.clone())
            .unwrap_or_default();
        let saved_variant = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.variant.clone())
            .unwrap_or_default();
        let saved_policy = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.extra.get("online_policy"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unspecified")
            .to_string();
        ui.horizontal(|ui| {
            ui.label("Launch args");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.launch_args).hint_text(
                    if saved_args.is_empty()
                    {
                        "-nointro -windowed".to_string()
                    }
                    else
                    {
                        format!("saved: {saved_args}")
                    },
                ),
            );
            if ui
                .button("Save args")
                .on_hover_text("Set this profile's launch arguments")
                .clicked()
            {
                self.save_launch_args();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Launcher");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.launch_executable).hint_text(
                    if saved_launcher.is_empty()
                    {
                        "game launcher path (blank = variant default)".to_string()
                    }
                    else
                    {
                        format!("saved: {saved_launcher}")
                    },
                ),
            );
            if ui
                .button("Save launcher")
                .on_hover_text("Launch this executable under the install root instead of the variant default")
                .clicked()
            {
                self.save_launch_executable();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Variant");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.profiles.variant).hint_text(
                    if saved_variant.is_empty()
                    {
                        "variant id (blank = install default)".to_string()
                    }
                    else
                    {
                        format!("saved: {saved_variant}")
                    },
                ),
            );
            if ui
                .button("Save variant")
                .on_hover_text(
                    "Bind this profile to a launch variant; an explicit --variant at launch still wins",
                )
                .clicked()
            {
                self.save_profile_variant();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Online policy");
            ui.monospace(&saved_policy);
            if ui
                .button("Single-player")
                .on_hover_text(
                    "Managed launches require a verified offline mode; otherwise the launch is refused",
                )
                .clicked()
            {
                self.set_profile_online_policy_from_ui(OnlinePolicy::SinglePlayer);
            }
            if ui.button("Online").clicked()
            {
                self.set_profile_online_policy_from_ui(OnlinePolicy::Online);
            }
            if ui.button("Clear").clicked()
            {
                self.set_profile_online_policy_from_ui(OnlinePolicy::Unspecified);
            }
        });
        if saved_policy == "online"
        {
            let mut acknowledged = is_profile_online_risk_acknowledged(
                &self.game_root(),
                &self.selected_profile,
            );
            if ui
                .checkbox(
                    &mut acknowledged,
                    "Acknowledge online play with this profile's mods",
                )
                .on_hover_text(
                    "Online play with mods can violate the game's terms or fail anti-cheat; \
                     the manager cannot verify a modded profile is clean",
                )
                .changed()
            {
                self.acknowledge_online_risk_from_ui(acknowledged);
            }
        }
    }
}
