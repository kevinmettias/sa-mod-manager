//! The Play tab: environment, file rules, patches, preset remix, launch options and cleanup.

use eframe::egui;
use super::cards::CARD_GAP;
use super::page_parts::card_group;
use super::super::window::ManagerWindow;
use super::{CowStatus, human_bytes, LAUNCH_ARGS_FIELD_WIDTH, BTreeSet, WIDE_FIELD_WIDTH, MEDIUM_FIELD_WIDTH, list_profile_patches, COMPACT_FIELD_WIDTH, PresetDifference, PresetValueAt, ANALYSIS_NOTES_MAX_HEIGHT, readiness_label, DeploymentMode, vfs_provider_status};

mod environment;
mod skipped_files;
mod ignore_files;
mod file_winners;
mod patches;
mod preset_remix;
mod pending_run_cleanup;
mod launch_options;
mod vfs_launch;
mod executables;
mod overwrite_files;

/// How many rules there are, or what they are for while there is none.
fn rules_in_words(count: usize, none: &str) -> String
{
    return match count
    {
        0 => none.to_string(),
        1 => "1 rule".to_string(),
        count => format!("{count} rules"),
    };
}

impl ManagerWindow
{
    pub(crate) fn run_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        self.run_panel_head(ui);
        if !self.pending_runs.is_empty()
        {
            self.run_panel_pending_runs(ui);
        }
        self.run_panel_launch_options(ui);
        self.run_panel_checks(ui);
        card_group(ui, "Files and settings of this profile", |ui| {
            self.run_panel_skipped_files(ui);
            self.run_panel_ignore_files(ui);
            self.run_panel_winners(ui);
            self.run_panel_patches(ui);
            self.run_panel_preset_remix(ui);
        });
        card_group(ui, "Other ways to play", |ui| {
            self.run_panel_environment_section(ui);
            self.run_panel_vfs(ui);
            self.executables_editor(ui);
        });
        card_group(ui, "In the game folder", |ui| {
            self.run_panel_infrastructure(ui);
            self.overwrite_panel(ui);
        });
        if self.pending_runs.is_empty()
        {
            self.run_panel_pending_runs(ui);
        }
    }
}
