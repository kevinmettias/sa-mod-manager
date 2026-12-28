//! What the doctor found: the worst first, each with what mends it.

use eframe::egui;
use super::super::super::state::UiTab;
use super::super::super::window::ManagerWindow;
use super::super::chips::{choice, toggle};
use super::super::compact_text::{plainly, with_commands};
use super::super::icons::{ICON_SIDE, Icon};
use super::super::page_parts::{FoldCommand, fold_card, told};
use crate::prelude::{Finding, Severity};
use crate::theme::{self, colors};

/// The severities, the worst first, each with the word for several of them.
const SEVERITIES: [(Severity, &str); 3] = [(Severity::Error, "Errors"), (Severity::Warning, "Warnings"), (Severity::Info, "Notes")];

/// The findings to list: the worst first, of those the ones that can be mended
/// here, and otherwise in the order they were found.
fn listed(findings: &[Finding], only: Option<Severity>, with_suppressed: bool) -> Vec<&Finding>
{
    let mut listed: Vec<&Finding> = SEVERITIES
        .iter()
        .filter(|(severity, _)| return only.is_none_or(|only| return only == *severity))
        .flat_map(|(severity, _)| return findings.iter().filter(|finding| return finding.severity == *severity))
        .filter(|finding| return with_suppressed || !finding.suppressed)
        .collect();
    let rank = |finding: &Finding| return SEVERITIES.iter().position(|(severity, _)| return *severity == finding.severity);
    listed.sort_by_key(|finding| return (rank(finding), finding.install_from.is_none()));
    return listed;
}

impl ManagerWindow
{
    /// Go to the Health page and open the finding with this id there, as soon as the
    /// game was checked.
    pub(crate) fn open_finding(&mut self, finding: &str)
    {
        self.asked_finding = Some(finding.to_string());
        self.tab = UiTab::Health;
    }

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
        let mut asked = self.asked_finding.take();
        // It has to be on the list to be shown there.
        only = only.filter(|_| return asked.is_none());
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
        let mut installed = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for (place, finding) in findings.into_iter().enumerate()
            {
                let source = finding.install_from.as_deref().map(|mod_id| return self.title_of_mod(mod_id));
                let is_asked_for = asked.take_if(|asked| return *asked == finding.id).is_some();
                if finding_card(ui, finding, source.as_deref(), &format!("{} {place}", finding.id), is_asked_for)
                {
                    installed.clone_from(&finding.install_from);
                }
            }
        });
        if let Some(mod_id) = installed
        {
            self.request_install_loader_files(&mod_id);
        }
    }
}

/// Show one finding, open when somebody was led to it. `source` names the mod whose
/// files mend it; whether they are asked for is the answer.
fn finding_card(ui: &mut egui::Ui, finding: &Finding, source: Option<&str>, key: &str, is_open: bool) -> bool
{
    let mut is_asked_for = false;
    let colors = colors(ui);
    let (icon, color) = match finding.severity
    {
        Severity::Error => (Icon::Warning, colors.danger),
        Severity::Warning => (Icon::Warning, colors.warning),
        Severity::Info => (Icon::Flag, colors.muted),
    };
    let about = source.map(|source| {
        return format!("Put what is missing into the game folder, from {source}. You are asked first, and it can be taken out again.");
    });
    let command = about.as_deref().map(|about| return FoldCommand { icon: Icon::Import, label: "Install…", about, is_asked: &mut is_asked_for });
    let [title, about] = [&finding.title, &finding.detail].map(|text| return plainly(text));
    fold_card(icon, &title, &about).keyed(key).colored(color).commanded(command).asked_for(is_open).told_inside().show(ui, |ui| {
        ui.add(egui::Label::new(with_commands(ui, &finding.detail)).wrap());
        if let Some(fix) = &finding.suggested_fix
        {
            ui.horizontal_top(|ui| {
                Icon::Check.show(ui, ICON_SIDE, colors.accent);
                ui.add(egui::Label::new(with_commands(ui, fix)).wrap());
            });
        }
        // Names of files and numbers, for whoever looks closer.
        for evidence in finding.evidence.iter().filter(|evidence| return !finding.detail.contains(evidence.as_str()))
        {
            let evidence = egui::RichText::new(evidence).monospace().size(theme::SMALL_SIZE).color(colors.muted);
            ui.add(egui::Label::new(evidence).wrap());
        }
    });
    return is_asked_for;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::preferences::UiPreferences;
    use crate::prelude::{FixtureValue, collect_doctor_report};
    use crate::test_support::test_fixture_root;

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
            install_from: None,
        };
    }

    #[test]
    fn a_finding_that_was_asked_for_is_opened_once()
    {
        let root = test_fixture_root("asked-finding");
        std::fs::create_dir_all(&root).fixture("create the game folder");
        let mut window = ManagerWindow::new(root.clone(), UiPreferences::default());
        window.open_finding("warning");
        assert_eq!(window.tab, UiTab::Health);
        let context = egui::Context::default();
        let mut draw = |window: &mut ManagerWindow| {
            let _ = context.run(egui::RawInput::default(), |context| {
                egui::CentralPanel::default().show(context, |ui| window.findings_list(ui));
            });
        };
        window.doctor = None;
        draw(&mut window);
        assert_eq!(window.asked_finding.as_deref(), Some("warning"), "it waits until the game was checked");
        let mut report = collect_doctor_report(&root).fixture("the game is checked");
        report.findings = vec![finding("note", Severity::Info, false), finding("warning", Severity::Warning, false)];
        window.doctor = Some(report);
        draw(&mut window);
        assert_eq!(window.asked_finding, None);
        std::fs::remove_dir_all(root).fixture("remove the game folder");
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
        let [first, second] = ["found first", "can be mended"].map(|id| return finding(id, Severity::Warning, false));
        let findings = [first, Finding { install_from: Some("essentials".to_string()), ..second }];
        assert_eq!(listed(&findings, None, false).first().map(|finding| return finding.id.as_str()), Some("can be mended"));
    }
}
