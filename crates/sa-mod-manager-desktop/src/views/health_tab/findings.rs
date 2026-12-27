//! What the doctor found: the worst first, each with what mends it.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::chips::{choice, toggle};
use super::super::icons::{ICON_SIDE, Icon};
use super::super::page_parts::{fold_card, told};
use crate::prelude::{Finding, Severity};
use crate::theme::colors;

/// The severities, the worst first, each with the word for several of them.
const SEVERITIES: [(Severity, &str); 3] = [(Severity::Error, "Errors"), (Severity::Warning, "Warnings"), (Severity::Info, "Notes")];

/// The findings to list: the worst first, and each kind in the order it was found.
fn listed(findings: &[Finding], only: Option<Severity>, with_suppressed: bool) -> Vec<&Finding>
{
    return SEVERITIES
        .iter()
        .filter(|(severity, _)| return only.is_none_or(|only| return only == *severity))
        .flat_map(|(severity, _)| return findings.iter().filter(|finding| return finding.severity == *severity))
        .filter(|finding| return with_suppressed || !finding.suppressed)
        .collect();
}

impl ManagerWindow
{
    pub(in crate::views) fn findings_list(&mut self, ui: &mut egui::Ui)
    {
        let Some(report) = &self.doctor else
        {
            match self.health_check.failure()
            {
                Some(reason) => told(ui, &format!("The game could not be checked: {reason}")),
                None => told(ui, "Looking at the game, its mods and its saves."),
            }
            return;
        };
        let id = ui.make_persistent_id("shown_severity");
        let mut only: Option<Severity> = ui.data(|data| return data.get_temp(id)).flatten();
        let count = |severity: Option<Severity>| return listed(&report.findings, severity, self.doctor_show_suppressed).len();
        let counts = SEVERITIES.map(|(severity, word)| return (severity, word, count(Some(severity))));
        let all = count(None);
        ui.horizontal_wrapped(|ui| {
            choice(ui, &mut only, None, "All", Some(all));
            for (severity, word, count) in counts
            {
                choice(ui, &mut only, Some(severity), word, Some(count));
            }
            ui.add_space(8.0);
            toggle(ui, &mut self.doctor_show_suppressed, Icon::EyeOff, "Suppressed").on_hover_text("Also list what was put aside");
        });
        ui.data_mut(|data| data.insert_temp(id, only));
        let findings = listed(&report.findings, only, self.doctor_show_suppressed);
        if findings.is_empty()
        {
            told(ui, if all == 0 { "Everything looks right." } else { "None of this kind." });
        }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for (place, finding) in findings.into_iter().enumerate()
            {
                finding_card(ui, finding, &format!("{} {place}", finding.id));
            }
        });
    }
}

fn finding_card(ui: &mut egui::Ui, finding: &Finding, key: &str)
{
    let colors = colors(ui);
    let (icon, color) = match finding.severity
    {
        Severity::Error => (Icon::Warning, colors.danger),
        Severity::Warning => (Icon::Warning, colors.warning),
        Severity::Info => (Icon::Flag, colors.muted),
    };
    fold_card(icon, &finding.title, &finding.detail).keyed(key).colored(color).show(ui, |ui| {
        ui.add(egui::Label::new(&finding.detail).wrap());
        for evidence in &finding.evidence
        {
            ui.add(egui::Label::new(egui::RichText::new(evidence).monospace()).wrap());
        }
        if let Some(fix) = &finding.suggested_fix
        {
            ui.horizontal_top(|ui| {
                Icon::Check.show(ui, ICON_SIDE, colors.accent);
                ui.add(egui::Label::new(fix).wrap());
            });
        }
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn finding(id: &str, severity: Severity, suppressed: bool) -> Finding
    {
        return Finding {
            id: id.to_string(),
            severity,
            category: String::new(),
            title: id.to_string(),
            detail: String::new(),
            evidence: Vec::new(),
            suppressed,
            suggested_fix: None,
        };
    }

    #[test]
    fn the_worst_comes_first_and_what_was_put_aside_only_on_request()
    {
        let findings = [
            finding("note", Severity::Info, false),
            finding("warning", Severity::Warning, false),
            finding("put aside", Severity::Error, true),
            finding("error", Severity::Error, false),
        ];
        let names = |only, with_suppressed| return listed(&findings, only, with_suppressed).iter().map(|finding| return finding.id.as_str()).collect::<Vec<_>>();
        assert_eq!(names(None, false), ["error", "warning", "note"]);
        assert_eq!(names(None, true), ["put aside", "error", "warning", "note"]);
        assert_eq!(names(Some(Severity::Warning), true), ["warning"]);
    }
}
