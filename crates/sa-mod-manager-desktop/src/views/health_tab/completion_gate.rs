//! The completion gate: how far the selected profile is from being called finished.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::chips::badge;
use super::super::hint::Explained;
use super::super::hints;
use super::super::page_parts::{left_label, told};
use crate::theme::colors;

/// The names of the rungs stand in a column this wide.
const GATE_NAME: f32 = 170.0;

/// What the word on a rung means.
fn in_words(status: &str) -> &'static str
{
    return match status
    {
        "ok" => "It is in order",
        "attention" => "You should look at it",
        "blocked" => "It keeps the profile from being finished",
        "manual" => "Only a person can judge it",
        _ => "There is not enough to go by yet",
    };
}

impl ManagerWindow
{
    pub(in crate::views) fn completion_gate_panel(&mut self, ui: &mut egui::Ui)
    {
        if ui
            .button("Measure gate")
            .explained(&hints::health::MEASURE)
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
        )).explained(&hints::health::GATE_SUMMARY);
        if report.profile != self.selected_profile
        {
            ui.weak(format!(
                "Measured for {}; measure again for the selected profile.",
                report.profile
            )).explained(&hints::health::GATE_OTHER);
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
                let status = item.status.label();
                badge(ui, status, color).explained(hints::health::GATE_STATUS.named(status).now(in_words(status)));
                left_label(ui, hints::health::GATE_ITEM.named(&item.id).now(&item.title), GATE_NAME);
                ui.add(egui::Label::new(&item.detail).wrap()).explained(&hints::health::GATE_DETAIL);
            });
        }
    }
}
