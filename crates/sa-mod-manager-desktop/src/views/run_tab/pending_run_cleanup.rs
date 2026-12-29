//! The runs whose files still lie in the game folder, and what of the game
//! itself is there.

use eframe::egui;
use super::super::super::window::{
    PendingRunStatus, ManagerWindow,
};
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{ListLine, fold_card, titled_card, told};
use crate::theme::colors;

/// What became of a run, in words, and whether its files can be cleaned.
fn status_in_words(status: PendingRunStatus) -> &'static str
{
    return match status
    {
        PendingRunStatus::Running => "The game is running",
        PendingRunStatus::Stale => "The game has ended",
        PendingRunStatus::Unknown => "Not known whether the game still runs",
        PendingRunStatus::Invalid => "Its record cannot be read",
    };
}

impl ManagerWindow
{
    /// The files that runs left in the game folder, with the way to take them out.
    pub(in crate::views) fn run_panel_pending_runs(&mut self, ui: &mut egui::Ui)
    {
        let runs: Vec<_> = self.pending_runs.iter().cloned().chain(self.untracked_pending_run()).collect();
        titled_card(ui, Icon::Remove, &hints::launch::EARLIER_RUNS, |ui| {
            told(ui, "These runs left files of mods in the game folder. Those of a game that has ended can be taken out; a running game keeps its own.");
            let colors = colors(ui);
            for record in runs
            {
                let is_running = record.status == PendingRunStatus::Running;
                let color = match record.status
                {
                    PendingRunStatus::Running => colors.accent,
                    PendingRunStatus::Stale => colors.warning,
                    PendingRunStatus::Unknown | PendingRunStatus::Invalid => colors.danger,
                };
                let status = status_in_words(record.status);
                let process = record.pid.map(|pid| return format!("process {pid}  ·  ")).unwrap_or_default();
                let about = format!("{process}{}", record.detail);
                let line = ListLine {
                    icon: if is_running { Icon::Play } else { Icon::Warning },
                    color,
                    title: status,
                    told: &about,
                    is_chosen: false,
                };
                let journal = record.journal.display().to_string();
                let response = line.show(ui, |ui| {
                    let clean = labeled_button(ui, Icon::Remove, "Clean", Weight::Plain).explained(&hints::launch::RUN_CLEAN);
                    if clean.clicked()
                    {
                        self.request_cleanup_record(record);
                    }
                });
                response.explained(hints::launch::EARLIER_RUN.named(status).about(format!("Its record: {journal}")));
            }
            ui.horizontal(|ui| {
                if labeled_button(ui, Icon::Remove, "Clean all that ended", Weight::Main)
                    .explained(&hints::launch::RUN_CLEAN_ALL)
                    .clicked()
                {
                    self.request_cleanup_finished();
                }
                if labeled_button(ui, Icon::Reload, "Look again", Weight::Plain).explained(&hints::launch::RUNS_LOOK_AGAIN).clicked()
                {
                    self.refresh_pending_runs();
                }
            });
        });
    }

    /// That no run left anything, as a line among the others about the game folder.
    pub(in crate::views) fn no_pending_runs(&mut self, ui: &mut egui::Ui)
    {
        fold_card(Icon::Remove, &hints::launch::EARLIER_RUNS, "None are left in the game folder").show(ui, |ui| {
            told(ui, "The files of the mods are taken out when the game ends. Where that did not happen, the run is listed here with the way to clean it up.");
            if labeled_button(ui, Icon::Reload, "Look again", Weight::Plain).explained(&hints::launch::RUNS_LOOK_AGAIN).clicked()
            {
                self.refresh_pending_runs();
            }
        });
    }

    /// The programs and loaders the package expects in the game folder.
    pub(in crate::views) fn run_panel_infrastructure(&mut self, ui: &mut egui::Ui)
    {
        let items = &self.state.infrastructure;
        let brought: Vec<bool> = items.iter().map(|item| return !item.present && self.comes_with_a_run(&item.label)).collect();
        let present = items.iter().filter(|item| return item.present).count().saturating_add(brought.iter().filter(|is_brought| return **is_brought).count());
        let state = if present == items.len() { format!("All {present} are there when you play") } else { format!("{present} of {} are there", items.len()) };
        fold_card(Icon::Game, &hints::launch::PROGRAMS, &state).show(ui, |ui| {
            let colors = colors(ui);
            for (item, is_brought) in items.iter().zip(brought)
            {
                let is_there = item.present || is_brought;
                let path = item.path.display().to_string();
                let line = ListLine {
                    icon: if is_there { Icon::Check } else { Icon::Minus },
                    color: if is_there { colors.done } else { colors.faint },
                    title: &item.label,
                    told: &path,
                    is_chosen: false,
                };
                let state = match (item.present, is_brought)
                {
                    (true, _) => format!("It is there: {path}"),
                    (false, true) => format!("A mod of this profile puts it there for as long as you play: {path}"),
                    (false, false) => format!("It is not there: {path}"),
                };
                let said = hints::launch::PROGRAM_ROW.named(&item.label).now(state);
                let response = line.show(ui, |ui| {
                    if !item.present
                    {
                        ui.label(crate::theme::muted(ui, if is_brought { "Comes with a run" } else { "Not there" })).explained(said.clone());
                    }
                });
                response.explained(said);
            }
        });
    }
}
