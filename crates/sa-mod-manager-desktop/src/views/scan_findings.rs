//! What the last look at the mods found that wants to be looked at: what the
//! loader wrote when the game last ran, and what is wrong with the scripts.
//! Every place that tells of it counts it here, so that all give one figure.

use eframe::egui;
use super::super::state::UiTab;
use super::super::window::ManagerWindow;
use super::hint::Explained;
use super::hints;
use super::icons::Icon;
use super::page_parts::notice_with;
use crate::prelude::{FolderLoaderLogSummary, RuntimeCapability, ScriptDiagnostics};
use crate::theme::{self, colors};

/// How many lines of the log are shown. The rest is only counted.
const MOST_LINES: usize = 8;

/// How many lines of the log say that something was not loaded as it should be.
/// The loader goes on after each of them, so an error is no more than a warning.
pub(super) fn warnings_of_loader(log: &FolderLoaderLogSummary) -> usize
{
    return log.errors.len().saturating_add(log.warnings.len());
}

/// `1 warning` or `4 warnings`.
pub(super) fn warnings_in_words(log: &FolderLoaderLogSummary) -> String
{
    return match warnings_of_loader(log)
    {
        1 => "1 warning".to_string(),
        count => format!("{count} warnings"),
    };
}

pub(super) fn issues_of_scripts(found: &ScriptDiagnostics) -> usize
{
    return found.blacklisted_plugins.len().saturating_add(found.fxt_conflicts.len()).saturating_add(found.script_issues.len());
}

/// What the loader wrote about the last run, line by line, and folded below
/// it the lines it writes on every healthy run. Draws nothing for a run
/// without either.
pub(super) fn loader_warnings(ui: &mut egui::Ui, log: &FolderLoaderLogSummary, loader_label: &str)
{
    warned_lines(ui, log, loader_label);
    expected_lines(ui, log, loader_label);
}

fn warned_lines(ui: &mut egui::Ui, log: &FolderLoaderLogSummary, loader_label: &str)
{
    let count = warnings_of_loader(log);
    if count == 0
    {
        return;
    }
    let warning = colors(ui).warning;
    notice_with(ui, Icon::Warning, warning, |ui| {
        let title = theme::strong(ui, format!("{loader_label} wrote this down when the game last ran"), theme::BODY_SIZE);
        ui.label(title).explained(hints::content::LOADER_WARNED.now(warnings_in_words(log)));
        for line in log.errors.iter().chain(&log.warnings).take(MOST_LINES)
        {
            ui.add(egui::Label::new(line).wrap()).explained(&hints::content::LOADER_LINE);
        }
        let more = count.saturating_sub(MOST_LINES);
        if more > 0 || log.truncated
        {
            let told = if more > 0 { format!("And {more} more in its log.") } else { "Its log goes on.".to_string() };
            ui.label(theme::muted(ui, told)).explained(&hints::content::MORE_LINES);
        }
    });
}

/// The lines the game's package says the loader writes on every healthy run,
/// folded, each with why, so nobody has to wonder where they went.
fn expected_lines(ui: &mut egui::Ui, log: &FolderLoaderLogSummary, loader_label: &str)
{
    let title = match log.expected.len()
    {
        0 => return,
        1 => format!("1 line {loader_label} writes on every run, which is not a problem"),
        count => format!("{count} lines {loader_label} writes on every run, which are not a problem"),
    };
    let folded = super::cards::fold(theme::muted(ui, title)).id_salt("expected-loader-lines").show(ui, |ui| {
        for expected in &log.expected
        {
            ui.add(egui::Label::new(theme::muted(ui, &expected.line)).wrap()).explained(&hints::content::USUAL_LINE);
            ui.add(egui::Label::new(theme::muted(ui, format!("    {}", expected.why))).wrap()).explained(&hints::content::USUAL_LINE);
        }
    });
    folded.header_response.explained(&hints::content::USUAL_LINES);
}

impl ManagerWindow
{
    /// Open the page that shows what is wrong with the scripts.
    pub(super) fn show_script_issues(&mut self)
    {
        let Some(category) = self.content_categories().for_capability(RuntimeCapability::ScriptInventory) else
        {
            return;
        };
        self.content.category = Some(category);
        self.tab = UiTab::Content;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_log_with_warnings_alone_counts_them()
    {
        let log = |errors: &[&str], warnings: &[&str]| {
            let [errors, warnings] = [errors, warnings].map(|lines| return lines.iter().map(|line| return (*line).to_string()).collect());
            return FolderLoaderLogSummary { errors, warnings, ..FolderLoaderLogSummary::default() };
        };
        assert_eq!(warnings_in_words(&log(&["a"], &[])), "1 warning");
        assert_eq!(warnings_in_words(&log(&[], &["b"])), "1 warning");
        assert_eq!(warnings_in_words(&log(&["a"], &["b", "c"])), "3 warnings");
    }
}
