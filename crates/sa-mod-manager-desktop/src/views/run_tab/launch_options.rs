//! How the next launch of the profile is done.

use eframe::egui;
use crate::views::switch::switch_line;
use super::super::super::window::{
    LaunchSaveSet, ManagerWindow,
};
use super::super::chips::choice;
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::Icon;
use super::super::page_parts::{picker, titled_card, told};
use super::DeploymentMode;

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
            ["Isolated", "Plays from a copy of the game, beside it. The game folder itself is never written to."]
        }
        DeploymentMode::Vfs => {
            ["Virtual files", "The mods are laid over the game while it runs, and nothing is copied. Experimental."]
        }
    };
}

/// What is said about a way to launch.
fn mode_hint(mode: DeploymentMode) -> &'static Hint
{
    return match mode
    {
        DeploymentMode::Native => &hints::launch::MODE_IN_GAME_FOLDER,
        DeploymentMode::Environment => &hints::launch::MODE_ISOLATED,
        DeploymentMode::Vfs => &hints::launch::MODE_VIRTUAL,
    };
}

/// An option with its name in the column at the left.
fn option_line(ui: &mut egui::Ui, option: &Hint, draw: impl FnOnce(&mut egui::Ui))
{
    ui.horizontal(|ui| {
        let line = egui::vec2(OPTION_NAME, OPTION_HEIGHT);
        ui.allocate_ui_with_layout(line, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(OPTION_NAME);
            ui.label(option.name).explained(option);
        });
        draw(ui);
    });
}

impl ManagerWindow
{
    pub(in crate::views) fn run_panel_launch_options(&mut self, ui: &mut egui::Ui)
    {
        let previous = self.deployment_mode();
        let mut mode = previous;
        let mut allow_cloud = self.allow_cloud;
        titled_card(ui, Icon::Play, &hints::launch::LAUNCH_OPTIONS, |ui| {
            option_line(ui, &hints::launch::WAY_OF_MODS, |ui| {
                for own in [DeploymentMode::Native, DeploymentMode::Environment, DeploymentMode::Vfs]
                {
                    let [name, _] = mode_in_words(own);
                    choice(ui, &mut mode, own, name, None).explained(mode_hint(own));
                }
            });
            told(ui, mode_in_words(mode)[1]);
            match mode
            {
                DeploymentMode::Native => {}
                DeploymentMode::Environment => self.isolated_copy(ui),
                DeploymentMode::Vfs => self.virtual_files(ui, false),
            }
            ui.add_space(4.0);
            option_line(ui, &hints::launch::SAVES_OF_LAUNCH, |ui| self.launch_save_picker(ui));
            told(ui, "For the next launch. In the game folder, the saves are shared unless a save set is chosen.");
            switch_line(ui, &mut allow_cloud, "Allow a save folder that a cloud service keeps in step").explained(&hints::launch::CLOUD_SAVES);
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
            LaunchSaveSet::Default => "Saves of this profile".to_string(),
            LaunchSaveSet::Shared => "Shared (unmanaged)".to_string(),
            LaunchSaveSet::Named(name) => name.clone(),
        };
        let shown = picker("launch_save_set").selected_text(current.as_str()).show_ui(ui, |ui| {
            let launch = &mut self.save_panel.launch;
            if ui.selectable_label(matches!(launch, LaunchSaveSet::Default), "Saves of this profile (asks at first use)").explained(&hints::launch::SAVES_DEFAULT).clicked()
            {
                *launch = LaunchSaveSet::Default;
            }
            if ui.selectable_label(matches!(launch, LaunchSaveSet::Shared), "Shared (no managed saves)").explained(&hints::launch::SAVES_SHARED).clicked()
            {
                *launch = LaunchSaveSet::Shared;
            }
            for name in names
            {
                let is_chosen = matches!(&*launch, LaunchSaveSet::Named(current) if *current == name);
                if ui.selectable_label(is_chosen, &name).explained(hints::launch::SAVES_NAMED.named(&name)).clicked()
                {
                    *launch = LaunchSaveSet::Named(name);
                }
            }
        });
        shown.response.explained(hints::launch::SAVES_OF_LAUNCH.now(current));
    }
}
