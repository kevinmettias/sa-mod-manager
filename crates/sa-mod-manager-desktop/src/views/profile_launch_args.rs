//! The profile's launch arguments, launcher and bound variant editor.

use eframe::egui;
use crate::views::switch::switch_line;
use super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::hint::Explained;
use super::hints;
use super::{LAUNCH_ARGS_FIELD_WIDTH, OnlinePolicy, is_profile_online_risk_acknowledged};

impl ManagerWindow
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
            ui.label("Launch args").explained(&hints::profiles::LAUNCH_ARGS);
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
            )
            .explained(hints::profiles::LAUNCH_ARGS.now(in_words(&saved_args)));
            if ui.button("Save args").explained(&hints::profiles::SAVE_ARGS).clicked()
            {
                self.save_launch_args();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Launcher").explained(&hints::profiles::LAUNCHER);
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
            )
            .explained(hints::profiles::LAUNCHER.now(in_words(&saved_launcher)));
            if ui.button("Save launcher").explained(&hints::profiles::SAVE_LAUNCHER).clicked()
            {
                self.save_launch_executable();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Variant").explained(&hints::profiles::VARIANT);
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
            )
            .explained(hints::profiles::VARIANT.now(in_words(&saved_variant)));
            if ui.button("Save variant").explained(&hints::profiles::SAVE_VARIANT).clicked()
            {
                self.save_profile_variant();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Online policy").explained(&hints::profiles::ONLINE_POLICY);
            ui.monospace(&saved_policy).explained(hints::profiles::ONLINE_POLICY.now(&saved_policy));
            if ui.button("Single-player").explained(&hints::profiles::SINGLE_PLAYER).clicked()
            {
                self.set_profile_online_policy_from_ui(OnlinePolicy::SinglePlayer);
            }
            if ui.button("Online").explained(&hints::profiles::ONLINE).clicked()
            {
                self.set_profile_online_policy_from_ui(OnlinePolicy::Online);
            }
            if ui.button("Clear").explained(&hints::profiles::NO_POLICY).clicked()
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
            if switch_line(ui, &mut acknowledged, "Acknowledge online play with this profile's mods")
                .explained(&hints::profiles::ONLINE_RISK)
                .changed()
            {
                self.acknowledge_online_risk_from_ui(acknowledged);
            }
        }
    }
}

/// What the profile has saved for a field, said beside the field.
fn in_words(saved: &str) -> String
{
    return if saved.is_empty() { "Nothing is saved".to_string() } else { format!("Saved: {saved}") };
}
