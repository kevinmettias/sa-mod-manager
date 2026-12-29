//! The Play tab: environment, file rules, patches, preset remix, launch options and cleanup.

use eframe::egui;
use super::cards::CARD_GAP;
use super::game_facts::GameFacts;
use super::hints;
use super::page_columns::{PageColumn, columns_from, page_columns};
use super::page_parts::{card_group, page_head};
use super::moments::lasting;
use super::telemetry_tab::run_chart::{run_chart, whole_time};
use super::super::window::ManagerWindow;
use super::{CowStatus, human_bytes, LAUNCH_ARGS_FIELD_WIDTH, BTreeSet, WIDE_FIELD_WIDTH, MEDIUM_FIELD_WIDTH, list_profile_patches, COMPACT_FIELD_WIDTH, PresetDifference, PresetValueAt, ANALYSIS_NOTES_MAX_HEIGHT, DeploymentMode, vfs_provider_status};

/// The least a card about the game folder takes, where three stand beside each other.
const LEAST_FOLDER_CARD: f32 = 360.0;

mod before_play;
mod isolated_copy;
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
mod last_crash;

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
        let top = ui.cursor().top();
        page_head(ui, &hints::window::PAGE_PLAY, "How the selected profile is launched, and which of its files take part", |_| {});
        self.next_step_card(ui, 0.0);
        self.last_crash_card(ui);
        let has_loader = GameFacts::of(ui.ctx(), &self.inputs.game_root).loader.is_some();
        if !self.pending_runs.is_empty()
        {
            self.run_panel_pending_runs(ui);
        }
        page_columns(ui, self, [
            PageColumn::new(1.0, |window, ui| {
                window.run_panel_launch_options(ui);
                window.before_play(ui, has_loader);
            }),
            PageColumn::new(1.0, |window, ui| {
                card_group(ui, &hints::launch::FILES_AND_SETTINGS, |ui| {
                    window.run_panel_skipped_files(ui);
                    // Rules that somebody wrote are not lost from sight with the loader.
                    if has_loader || !window.ignore_patterns().is_empty()
                    {
                        window.run_panel_ignore_files(ui);
                    }
                    window.run_panel_winners(ui);
                    window.run_panel_patches(ui);
                    window.run_panel_preset_remix(ui);
                });
                card_group(ui, &hints::launch::OTHER_WAYS, |ui| {
                    // The way that is chosen has its state with the choice.
                    let mode = window.deployment_mode();
                    if mode != DeploymentMode::Environment
                    {
                        window.unused_copy(ui);
                    }
                    if mode != DeploymentMode::Vfs
                    {
                        window.run_panel_vfs(ui);
                    }
                    window.executables_editor(ui);
                });
            }),
        ]);
        self.what_is_in_the_folder(ui);
        let root = self.game_root();
        self.completion.follow(ui.ctx(), &self.save_source, &root);
        let brought = self.progress_of_runs();
        let of_this: Vec<_> = self.every_run().into_iter().filter(|run| return run.profile == self.selected_profile).map(|run| return self.with_name_of_profile(run)).collect();
        // Measured from the top of the page, so that scrolling changes nothing.
        let room = ui.clip_rect().height() - (ui.cursor().top() - top) - CARD_GAP;
        let title = format!("{} played with {}", lasting(whole_time(&of_this)), self.profile_label(&self.selected_profile));
        run_chart(ui, hints::telemetry::RUN_CHART.named(title), room, &of_this, &brought);
    }

    /// Beside each other below the two columns, which end at about the same height.
    fn what_is_in_the_folder(&mut self, ui: &mut egui::Ui)
    {
        card_group(ui, &hints::launch::GAME_FOLDER_NOW, |ui| {
            // Those that can be missing stand last, so that no gap is left between the others.
            columns_from(LEAST_FOLDER_CARD, ui, self, [
                PageColumn::new(1.0, |window, ui| window.overwrite_panel(ui)),
                PageColumn::new(1.0, |window, ui| {
                    if !window.state.infrastructure.is_empty()
                    {
                        window.run_panel_infrastructure(ui);
                    }
                }),
                PageColumn::new(1.0, |window, ui| {
                    if window.pending_runs.is_empty()
                    {
                        window.no_pending_runs(ui);
                    }
                }),
            ]);
        });
    }
}
