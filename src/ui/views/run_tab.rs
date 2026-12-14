//! The Play tab: environment, file rules, patches, preset remix, launch options and cleanup.

use eframe::egui;
use super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{CowStatus, human_bytes, LAUNCH_ARGS_FIELD_WIDTH, BTreeSet, WIDE_FIELD_WIDTH, MEDIUM_FIELD_WIDTH, list_profile_patches, COMPACT_FIELD_WIDTH, PresetDifference, PresetValueAt, ANALYSIS_NOTES_MAX_HEIGHT, summary_tile, SummaryTile, readiness_label, DeploymentMode, vfs_provider_status};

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


impl SanAndreasModUi
{

    pub(in crate::ui) fn run_panel(&mut self, ui: &mut egui::Ui)
    {
        self.run_panel_environment_section(ui);
        self.run_panel_skipped_files(ui);
        self.run_panel_ignore_files(ui);
        self.run_panel_winners(ui);
        self.run_panel_patches(ui);
        self.run_panel_preset_remix(ui);
        self.run_panel_cleanup_controls(ui);
    }
}
