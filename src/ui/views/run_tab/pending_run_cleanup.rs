//! The pending-run cleanup summary and controls, with the executables and overwrite panels beneath.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    PendingRunStatus, SanAndreasModUi,
};
use super::super::super::widgets::infrastructure_grid;
use super::{summary_tile, SummaryTile};

pub(in crate::ui::views) const PENDING_RUN_GRID_MIN_COL_WIDTH: f32 = 88.0;

pub(in crate::ui::views) fn count_pending_status(ui_state: &SanAndreasModUi, status: PendingRunStatus) -> usize
{
    return ui_state
        .pending_runs
        .iter()
        .filter(|record| record.status == status)
        .count();
}

impl SanAndreasModUi
{

    /// Render the pending-run cleanup summary and controls.
    pub(in crate::ui::views) fn run_panel_cleanup_controls(&mut self, ui: &mut egui::Ui)
    {
        ui.horizontal(|ui| {
            if ui
                .button("Clean selected")
                .on_hover_text("Delete the selected run's materialized files (asks first)")
                .clicked()
            {
                self.request_cleanup_selected();
            }
            if ui.button("Check status").clicked()
            {
                self.refresh_pending_runs();
            }
            if ui
                .button("Clean finished")
                .on_hover_text("Delete all finished runs' materialized files (asks first)")
                .clicked()
            {
                self.request_cleanup_finished();
            }
        });
        self.executables_editor(ui);
        ui.separator();
        self.overwrite_panel(ui);
        ui.separator();
        ui.heading("Temporary Files Cleanup");
        if self.pending_runs.is_empty()
        {
            ui.label("No temporary mod files are waiting for cleanup.");
        }
        else
        {
            let stale = count_pending_status(self, PendingRunStatus::Stale);
            let running = count_pending_status(self, PendingRunStatus::Running);
            let unknown = count_pending_status(self, PendingRunStatus::Unknown);
            let invalid = count_pending_status(self, PendingRunStatus::Invalid);
            ui.horizontal_wrapped(|ui| {
                summary_tile(ui, SummaryTile { label: "Finished", value: &stale.to_string() });
                summary_tile(ui, SummaryTile { label: "Running", value: &running.to_string() });
                summary_tile(ui, SummaryTile { label: "Unknown", value: &unknown.to_string() });
                summary_tile(ui, SummaryTile { label: "Invalid", value: &invalid.to_string() });
            });
            ui.label("Running games block cleanup. Finished runs can be cleaned safely from here.");
            let pending_runs = self.pending_runs.to_vec();
            egui::Grid::new("pending_run_grid")
                .striped(true)
                .min_col_width(PENDING_RUN_GRID_MIN_COL_WIDTH)
                .show(ui, |ui| {
                    ui.label("Status");
                    ui.label("PID");
                    ui.label("Detail");
                    ui.label("Cleanup record");
                    ui.label("");
                    ui.end_row();
                    for record in pending_runs
                    {
                        ui.monospace(record.status.to_string());
                        let pid = record
                            .pid
                            .map(|pid| pid.to_string())
                            .unwrap_or_else(|| "unknown".to_string());
                        ui.monospace(pid);
                        ui.label(&record.detail);
                        ui.monospace(record.journal.display().to_string());
                        if ui
                            .button("Clean")
                            .on_hover_text("Delete this run's materialized files (asks first)")
                            .clicked()
                        {
                            self.request_cleanup_record(record);
                        }
                        ui.end_row();
                    }
                });
        }
        ui.separator();
        ui.heading("Game Infrastructure");
        infrastructure_grid(ui, &self.state.infrastructure);

    }
}
