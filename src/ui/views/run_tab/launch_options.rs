//! Play Selected Profile: the profile summary and its launch buttons.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    LaunchSaveSet, SanAndreasModUi,
};
use super::super::super::widgets::selected_profile_entries;
use super::{summary_tile, SummaryTile, readiness_label, DeploymentMode};

impl SanAndreasModUi
{

    pub(in crate::ui::views) fn run_panel_launch_options(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Play Selected Profile");
        ui.separator();
        let active_count = selected_profile_entries(&self.state, &self.selected_profile)
            .iter()
            .filter(|entry| entry.enabled)
            .count();
        let profile_title = self.profile_label(&self.selected_profile);
        ui.horizontal_wrapped(|ui| {
            summary_tile(ui, SummaryTile { label: "Profile", value: &profile_title });
            summary_tile(ui, SummaryTile { label: "Enabled mods", value: &active_count.to_string() });
            summary_tile(ui, SummaryTile { label: "Cleanup", value: if self.pending_runs.is_empty() { "clear" } else { "needed" } });
            summary_tile(ui, SummaryTile { label: "Readiness", value: readiness_label(self) });
        });
        ui.label(
            "The run target (play the profile or a tool) lives in the top toolbar. This tab \
             configures tools and cleans up the temporary files left after a run.",
        );
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Deployment");
            let mut mode = self.deployment_mode();
            let previous = mode;
            egui::ComboBox::from_id_salt("deployment_mode")
                .selected_text(mode.label())
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut mode,
                        DeploymentMode::Native,
                        DeploymentMode::Native.label(),
                    );
                    ui.selectable_value(
                        &mut mode,
                        DeploymentMode::Environment,
                        DeploymentMode::Environment.label(),
                    );
                    ui.selectable_value(
                        &mut mode,
                        DeploymentMode::Vfs,
                        DeploymentMode::Vfs.label(),
                    );
                });
            if mode != previous
            {
                self.set_deployment_mode(mode);
            }
            ui.weak(
                "Isolated launches build the environment first when it is missing",
            );
        });
        ui.horizontal(|ui| {
            ui.label("Saves");
            let names: Vec<String> =
                self.save_panel.sets.iter().map(|set| set.name.clone()).collect();
            let current = match &self.save_panel.launch
            {
                LaunchSaveSet::Default => "Default vault".to_string(),
                LaunchSaveSet::Shared => "Shared (unmanaged)".to_string(),
                LaunchSaveSet::Named(name) => name.clone(),
            };
            egui::ComboBox::from_id_salt("launch_save_set")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            matches!(&self.save_panel.launch, LaunchSaveSet::Default),
                            "Default vault (first use prompts)",
                        )
                        .clicked()
                    {
                        self.save_panel.launch = LaunchSaveSet::Default;
                    }
                    if ui
                        .selectable_label(
                            matches!(&self.save_panel.launch, LaunchSaveSet::Shared),
                            "Shared (no managed saves)",
                        )
                        .clicked()
                    {
                        self.save_panel.launch = LaunchSaveSet::Shared;
                    }
                    for name in names
                    {
                        let selected = matches!(
                            &self.save_panel.launch,
                            LaunchSaveSet::Named(current) if current == &name
                        );
                        if ui.selectable_label(selected, &name).clicked()
                        {
                            self.save_panel.launch = LaunchSaveSet::Named(name.clone());
                        }
                    }
                });
            ui.weak(
                "For the next environment, VFS or native launch; native Play is shared \
                 unless a set is selected",
            );
        });
        let mut allow_cloud = self.allow_cloud;
        if ui
            .checkbox(
                &mut allow_cloud,
                "Allow a cloud-synced save root for managed launches",
            )
            .on_hover_text(
                "OneDrive and similar clients can race the managed save session. Enable this only \
                 after pausing sync or accepting the risk. The choice is saved for the Steam \
                 launch prompt too.",
            )
            .changed()
        {
            self.allow_cloud = allow_cloud;
            self.set_allow_cloud_saves(allow_cloud);
        }
    }
}
