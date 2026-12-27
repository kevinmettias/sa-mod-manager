//! The completion gate: how far the selected profile is from being called finished.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::chips::badge;
use super::super::page_parts::{left_label, told};
use crate::theme::colors;

/// The names of the rungs stand in a column this wide.
const GATE_NAME: f32 = 170.0;

impl ManagerWindow
{
    pub(in crate::views) fn completion_gate_panel(&mut self, ui: &mut egui::Ui)
    {
        if ui
            .button("Measure gate")
            .on_hover_text(
                "Measure the review's completion rungs for the selected profile \
                 (same as `report gate`)",
            )
            .clicked()
        {
            self.refresh_completion_gate();
        }
        let report = self.completion_gate.clone();
        let Some(report) = report
        else
        {
            told(ui, "Not measured for this profile yet.");
            return;
        };
        ui.weak(format!(
            "{} ok, {} attention, {} blocked, {} manual, {} unknown",
            report.summary.ok,
            report.summary.attention,
            report.summary.blocked,
            report.summary.manual,
            report.summary.unknown
        ));
        if report.profile != self.selected_profile
        {
            ui.weak(format!(
                "Measured for {}; measure again for the selected profile.",
                report.profile
            ));
            return;
        }
        for item in &report.items
        {
            let color = match item.status.label()
            {
                "ok" => colors(ui).done,
                "attention" => colors(ui).warning,
                "blocked" => colors(ui).danger,
                _ => colors(ui).muted,
            };
            ui.horizontal(|ui| {
                badge(ui, item.status.label(), color);
                left_label(ui, &item.id, GATE_NAME);
                ui.add(egui::Label::new(&item.detail).wrap());
            });
        }
    }
}
