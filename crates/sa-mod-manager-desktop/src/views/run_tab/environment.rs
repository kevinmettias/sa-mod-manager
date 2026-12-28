//! The isolated environment: build status, progress and its controls.

use eframe::egui;
use crate::views::switch::switch_line;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{fold_card, titled_card, told};
use super::super::progress_marks::progress_bar;
use crate::theme::colors;
use super::super::super::window::ManagerWindow;
use super::{CowStatus, human_bytes};

// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order
/// The run progress bar reserves 140 px.
pub(in crate::views) const PROGRESS_BAR_WIDE: f32 = 140.0;

impl ManagerWindow
{

    /// Render the isolated-environment status and controls.
    pub(in crate::views) fn run_panel_environment_section(&mut self, ui: &mut egui::Ui)
    {
        let profile = self.selected_profile.clone();
        let is_built = self.environment.as_ref().is_some_and(|(name, status)| return *name == profile && status.built);
        let state = if is_built { "Built for this profile" } else { "Plays from a folder beside the game, which is never written to" };
        fold_card(Icon::Folder, "Isolated environment", state).show(ui, |ui| {
            let build_progress = self
                .environment_progress
                .as_ref()
                .and_then(|slot| slot.lock().ok())
                .and_then(|guard| guard.clone());
            let status = self
                .environment
                .as_ref()
                .filter(|(name, _)| name == &profile)
                .map(|(_, status)| status.clone());
            let built = status.as_ref().map(|status| status.built).unwrap_or(false);
            match status.as_ref().filter(|status| status.built)
            {
                Some(status) => Self::environment_built_panel(ui, status),
                None =>
                {
                    told(
                        ui,
                        "No environment built for this profile. Build one to play without \
                         writing to the Steam folder.",
                    );
                }
            }
            if let Some(progress) = &build_progress
            {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{}: {} / {} file(s)",
                        progress.phase, progress.files_done, progress.files_total
                    ));
                    if progress.files_total > 0
                    {
                        let fraction = (progress.files_done as f32
                            / progress.files_total as f32)
                            .clamp(0.0, 1.0);
                        progress_bar(ui, PROGRESS_BAR_WIDE, fraction);
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui
                    .button(if built { "Rebuild" } else { "Build" })
                    .on_hover_text(
                        "Builds an isolated game root: base files are copied, and large assets \
                         are block-cloned where the volume supports it; no hardlinks",
                    )
                    .clicked()
                {
                    self.build_environment_now(ui.ctx());
                }
                if ui
                    .add_enabled(built, egui::Button::new("Verify"))
                    .on_hover_text("Check the environment against its manifest")
                    .clicked()
                {
                    self.verify_environment_now(ui.ctx());
                }
                let launch = ui
                    .add_enabled(
                        built && self.steam_launcher().is_none(),
                        egui::Button::new("Launch isolated"),
                    )
                    .on_hover_text(
                        "Run the environment's own executable. Hardlinked base assets share \
                         storage with the install, so an in-place write can reach it; use \
                         --copy for a full barrier",
                    );
                if self.steam_play_only(launch).clicked()
                {
                    if !self.try_request_managed_environment_launch(ui.ctx()) && built
                    {
                        self.launch_environment_now();
                    }
                }
                if ui
                    .add_enabled(built, egui::Button::new("Delete"))
                    .on_hover_text("Move the environment to the manager trash")
                    .clicked()
                {
                    self.request_delete_environment();
                }
            });
            if let Some(summary) = &self.summaries.environment_verify
            {
                ui.monospace(summary);
            }
        });
    }

    /// What is looked at before a launch, and what this launch does otherwise.
    /// Only a loader with folder priorities has a profile to put in use.
    pub(in crate::views) fn run_panel_checks(&mut self, ui: &mut egui::Ui, has_loader: bool)
    {
        let mut check_preflight = false;
        let categories = self.content_categories();
        let loader_label = categories.loader_folders().label();
        titled_card(ui, Icon::Check, "Before you play", |ui| {
            told(ui, "Both only look and tell. Play checks again by itself and stops when something is in the way.");
            ui.horizontal(|ui| {
                check_preflight = labeled_button(ui, Icon::Check, "Check for problems", Weight::Plain)
                    .on_hover_text("Look at the shapes of the mods and at what does not go together, as the command `preflight` does")
                    .clicked();
                if labeled_button(ui, Icon::Eye, "Preview changes", Weight::Plain)
                    .on_hover_text("Count files, sizes and overwritten destinations without writing")
                    .clicked()
                {
                    self.preview_run_plan();
                }
            });
            if let Some(summary) = &self.summaries.preflight
            {
                let color = if self.preflight_blocked { colors(ui).warning } else { colors(ui).text };
                ui.add(egui::Label::new(egui::RichText::new(summary).monospace().color(color)).wrap());
            }
            if let Some(summary) = &self.summaries.run_plan
            {
                ui.add(egui::Label::new(egui::RichText::new(summary).monospace()).wrap());
            }
            if has_loader
            {
                switch_line(ui, &mut self.profile_panel.activate, &format!("Activate managed {loader_label} profile for this launch"))
                .on_hover_text(format!(
                    "Writes Profile = SAMM_<profile> into the journaled {loader_label} config so a launch that \
                     does not pass the loader profile flag still uses this profile's priorities and IgnoreMods."
                ));
            }
            switch_line(ui, &mut self.force_preflight, "Play even when a check stands in the way").on_hover_text(
                "Materialize even when package review, compatibility rules, library drift or \
                 dependency checks block the run. Each override is recorded in the run journal, \
                 matching `prepare-run --force`.",
            );
        });
        if check_preflight
        {
            self.check_preflight();
        }
    }
}

impl ManagerWindow
{

    pub(in crate::views) fn environment_built_panel(ui: &mut egui::Ui, status: &CowStatus)
    {

            ui.label(format!("Built at {}", status.environment_root));
            if let Some(manifest) = &status.manifest
            {
                ui.weak(format!(
                    "{} base files ({} linked, {} copied), {} overlay files, {}",
                    manifest.stats.base.files,
                    manifest.stats.base.linked,
                    manifest.stats.base.copied,
                    manifest.stats.overlay_files,
                    human_bytes(manifest.stats.copied_bytes)
                ));
                if !manifest.recipe_sha256.is_empty()
                {
                    ui.weak(format!("recipe: {}", manifest.recipe_sha256));
                }
                if let Some(version) = manifest.game_version.as_deref()
                {
                    ui.weak(format!("game version: {version}"));
                }
            }
            ui.weak(if status.write_isolated
            {
                "Write isolation: no base file is hardlinked; each is copied or \
                 block-cloned, so an in-place write cannot reach the install."
            }
            else
            {
                "Write isolation: partial — this environment was built with --hardlink \
                 (shared storage); an in-place write can reach the base install. Rebuild \
                 without --hardlink for a full barrier."
            });
            if status.stale
            {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    if status.game_version_changed
                    {
                        "The installed game version changed since this environment was \
                         built; rebuild before launching."
                    }
                    else
                    {
                        "The profile changed since this environment was built; rebuild \
                         before launching."
                    },
                );
            }
            ui.weak(
                "Launch verifies every file first; a tampered tree is refused so the \
                 base install cannot be written accidentally.",
            );
    }
}
