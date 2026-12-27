//! The head of the Play page with the state of the profile, and how the next
//! launch of it is done.

use eframe::egui;
use crate::views::switch::switch_line;
use super::super::super::window::{
    LaunchSaveSet, ManagerWindow,
};
use super::super::super::widgets::selected_profile_entries;
use super::super::chips::choice;
use super::super::icons::Icon;
use super::super::page_parts::{Figure, figure_tiles, page_head, picker, titled_card, told};
use super::{readiness_label, DeploymentMode};
use crate::theme::colors;

/// The names of the options stand in a column this wide.
const OPTION_NAME: f32 = 110.0;
const OPTION_HEIGHT: f32 = 28.0;

/// A way to launch in words: its name, and what it does with the mods.
fn mode_in_words(mode: DeploymentMode) -> [&'static str; 2]
{
    return match mode
    {
        DeploymentMode::Native => [
            "In the game folder",
            "The files of the mods are copied into the game folder for the run, and each one is written down so it can be taken out again.",
        ],
        DeploymentMode::Environment => {
            ["Isolated", "Plays from a copy beside the game. It is built before the first launch, and the game folder is never written to."]
        }
        DeploymentMode::Vfs => {
            ["Virtual files", "The mods are laid over the game while it runs, and nothing is copied. Experimental."]
        }
    };
}

/// An option with its name in the column at the left.
fn option_line(ui: &mut egui::Ui, name: &str, draw: impl FnOnce(&mut egui::Ui))
{
    ui.horizontal(|ui| {
        let line = egui::vec2(OPTION_NAME, OPTION_HEIGHT);
        ui.allocate_ui_with_layout(line, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(OPTION_NAME);
            ui.label(name);
        });
        draw(ui);
    });
}

impl ManagerWindow
{
    pub(in crate::views) fn run_panel_head(&mut self, ui: &mut egui::Ui)
    {
        let enabled = selected_profile_entries(&self.state, &self.selected_profile).iter().filter(|entry| return entry.enabled).count();
        let profile = self.profile_label(&self.selected_profile);
        let is_clean = self.pending_runs.is_empty();
        let warning = colors(ui).warning;
        page_head(ui, "Play", "How the selected profile is launched, and which of its files take part", |_| {});
        figure_tiles(ui, &[
            Figure::new("Profile", profile),
            Figure::new("Enabled mods", enabled),
            Figure::new("Clean-up", if is_clean { "Nothing to do" } else { "Needed" }).colored_if(!is_clean, warning),
            Figure::new("State", readiness_label(self)).colored_if(readiness_label(self) != "Ready", warning),
        ]);
    }

    pub(in crate::views) fn run_panel_launch_options(&mut self, ui: &mut egui::Ui)
    {
        let previous = self.deployment_mode();
        let mut mode = previous;
        let mut allow_cloud = self.allow_cloud;
        titled_card(ui, Icon::Play, "How it is launched", |ui| {
            option_line(ui, "Mods", |ui| {
                for own in [DeploymentMode::Native, DeploymentMode::Environment, DeploymentMode::Vfs]
                {
                    let [name, about] = mode_in_words(own);
                    choice(ui, &mut mode, own, name, None).on_hover_text(format!("{}\n{about}", own.label()));
                }
            });
            told(ui, mode_in_words(mode)[1]);
            option_line(ui, "Saves", |ui| self.launch_save_picker(ui));
            told(ui, "For the next launch. In the game folder, the saves are shared unless a save set is chosen.");
            switch_line(ui, &mut allow_cloud, "Allow a save folder that a cloud service keeps in step").on_hover_text(
                "OneDrive and similar clients can race the managed save session. Enable this only \
                 after pausing sync or accepting the risk. The choice is saved for the Steam \
                 launch prompt too.",
            );
        });
        if mode != previous
        {
            self.set_deployment_mode(mode);
        }
        if allow_cloud != self.allow_cloud
        {
            self.allow_cloud = allow_cloud;
            self.set_allow_cloud_saves(allow_cloud);
        }
    }

    fn launch_save_picker(&mut self, ui: &mut egui::Ui)
    {
        let names: Vec<String> = self.save_panel.sets.iter().map(|set| return set.name.clone()).collect();
        let current = match &self.save_panel.launch
        {
            LaunchSaveSet::Default => "Default vault".to_string(),
            LaunchSaveSet::Shared => "Shared (unmanaged)".to_string(),
            LaunchSaveSet::Named(name) => name.clone(),
        };
        picker("launch_save_set").selected_text(current).show_ui(ui, |ui| {
            let launch = &mut self.save_panel.launch;
            if ui.selectable_label(matches!(launch, LaunchSaveSet::Default), "Default vault (first use prompts)").clicked()
            {
                *launch = LaunchSaveSet::Default;
            }
            if ui.selectable_label(matches!(launch, LaunchSaveSet::Shared), "Shared (no managed saves)").clicked()
            {
                *launch = LaunchSaveSet::Shared;
            }
            for name in names
            {
                let is_chosen = matches!(&*launch, LaunchSaveSet::Named(current) if *current == name);
                if ui.selectable_label(is_chosen, &name).clicked()
                {
                    *launch = LaunchSaveSet::Named(name);
                }
            }
        });
    }
}
