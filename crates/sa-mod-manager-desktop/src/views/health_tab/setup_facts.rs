//! How the game is set up, as far as the health check states it: small lines, so that
//! they do not stand among what somebody has to read.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::compact_text::plainly;
use super::super::hints;
use super::super::icons::Icon;
use super::super::page_parts::{fact_line, titled_card};
use super::explained_whole;
use crate::prelude::{DoctorReport, Fact, Finding};

/// The facts with what is told of each, that of the game's version first.
fn facts(report: &DoctorReport) -> Vec<(&Fact, &Finding)>
{
    let mut facts: Vec<(&Fact, &Finding)> = report.findings.iter().filter(|finding| return !finding.suppressed).filter_map(|finding| return Some((finding.fact.as_ref()?, finding))).collect();
    facts.sort_by_key(|(_, finding)| return finding.category != "runtime");
    return facts;
}

impl ManagerWindow
{
    pub(super) fn setup_facts(&self, ui: &mut egui::Ui)
    {
        let facts = self.doctor.as_ref().map(facts).unwrap_or_default();
        if facts.is_empty()
        {
            return;
        }
        titled_card(ui, Icon::Game, &hints::health::SETUP, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for (fact, finding) in facts
            {
                let about = if finding.detail.is_empty() { plainly(&finding.title) } else { format!("{}\n{}", plainly(&finding.title), plainly(&finding.detail)) };
                explained_whole(ui, hints::health::FACT.named(&fact.label).now(about), |ui| fact_line(ui, &fact.label, &fact.value));
            }
        });
    }
}
