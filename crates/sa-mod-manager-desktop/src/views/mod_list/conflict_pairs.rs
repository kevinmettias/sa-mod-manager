//! The drawer of the files that several mods bring: who wins between two of them, and the
//! files that no order can decide.

use eframe::egui::{self, vec2};
use super::super::super::window::ManagerWindow;
use super::super::chips::Chip;
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{ListLine, LongList, counted, list_lines, notice, titled_card, told_line};
use crate::prelude::ModConflictReport;
use crate::theme::{self, colors};

/// So many are listed until somebody asks for all: a large profile can have dozens.
const PAIRS_SHOWN: usize = 6;
const FILES_SHOWN: usize = 6;

/// What somebody wants done about a shared file.
enum Asked
{
    /// Have the second of these mods load after the first.
    Prefer([String; 2]),
    /// The file is to come from this mod.
    Choose([String; 2]),
    Clear(String),
}

/// A file that the order cannot decide.
struct Undecided<'r>
{
    file: &'r str,
    mods: Vec<String>,
    chosen: Option<&'r str>,
    /// Why the order cannot.
    why: &'static Hint,
}

fn undecided(report: &ModConflictReport) -> Vec<Undecided<'_>>
{
    let written = report.cross_kind.iter().map(|file| {
        return Undecided { file: &file.target, mods: file.providers(), chosen: file.chosen.as_deref(), why: &hints::mods::STEP_OVER_COPY };
    });
    let loaded_first = report.bootstrap.iter().map(|file| {
        return Undecided { file: &file.target, mods: file.providers.clone(), chosen: file.chosen.as_deref(), why: &hints::mods::ONCE_BEFORE };
    });
    return written.chain(loaded_first).collect();
}

impl ManagerWindow
{
    /// It looks by itself, and again after every change of the mods.
    pub(super) fn shared_files_drawer(&mut self, ui: &mut egui::Ui)
    {
        self.watch_shared_files(ui.ctx());
        let mut asked = None;
        match (self.shared_files.report(), self.shared_files.failure())
        {
            (Some(report), _) => asked = self.shared_files_found(ui, report),
            (None, Some(reason)) =>
            {
                notice(ui, Icon::Warning, colors(ui).warning, &format!("The mods could not be compared: {reason}")).explained(&hints::mods::UNCOMPARED);
            }
            (None, None) =>
            {
                ui.horizontal(|ui| {
                    let turning = ui.spinner();
                    let words = ui.label(theme::muted(ui, "Comparing the files of the mods that are on..."));
                    turning.union(words).explained(&hints::window::WORK_DONE_NOW);
                });
            }
        }
        match asked
        {
            Some(Asked::Prefer([winner, loser])) => self.prefer_conflict_pair(&winner, &loser),
            Some(Asked::Choose([file, provider])) => self.set_runtime_choice(&file, &provider),
            Some(Asked::Clear(file)) => self.clear_runtime_choice(&file),
            None => {}
        }
    }

    fn shared_files_found(&self, ui: &mut egui::Ui, report: &ModConflictReport) -> Option<Asked>
    {
        let undecided = undecided(report);
        if report.pairs.is_empty() && undecided.is_empty() && report.steps.shared == 0
        {
            notice(ui, Icon::Check, colors(ui).done, "No mod takes a file from another one.").explained(&hints::mods::NO_PAIRS);
            return None;
        }
        let mut asked = None;
        if !report.pairs.is_empty()
        {
            asked = self.pairs_card(ui, report);
        }
        if !undecided.is_empty()
        {
            asked = self.undecided_card(ui, &undecided).or(asked);
        }
        if report.steps.shared > 0
        {
            let files = counted(report.steps.shared, "file is", "files are");
            let told = format!("{files} written by the steps of several mods, {} of them still open. You choose in the details of a mod, under By hand.", report.steps.undecided);
            notice(ui, Icon::Edit, colors(ui).accent, &told).explained(&hints::mods::STEP_TARGETS);
        }
        return asked;
    }

    /// Two mods with the same files, and the way to have it the other way round.
    fn pairs_card(&self, ui: &mut egui::Ui, report: &ModConflictReport) -> Option<Asked>
    {
        return titled_card(ui, Icon::Content, &hints::mods::WHO_WINS, |ui| {
            let mut asked = None;
            let list = LongList::new(ui, "shared_pairs", [report.pairs.len(), PAIRS_SHOWN]);
            list_lines(ui, |ui| {
                for pair in report.pairs.iter().take(list.shown(ui))
                {
                    let [winner, loser] = [&pair.winner, &pair.loser].map(|id| return self.title_of_mod(id));
                    let title = format!("{winner} wins over {loser}");
                    let told = counted(pair.files, "file is in both", "files are in both");
                    let line = ListLine { icon: Icon::Content, color: colors(ui).accent, title: &title, told: &told, is_chosen: false };
                    let line = line.show(ui, |ui| {
                        let button = labeled_button(ui, Icon::Order, "Turn round", Weight::Plain);
                        if button.explained(hints::mods::PREFER.now(format!("{loser} would win"))).clicked()
                        {
                            asked = Some(Asked::Prefer([pair.winner.clone(), pair.loser.clone()]));
                        }
                    });
                    line.explained(hints::mods::PAIR.named(title.as_str()).now(told.as_str()));
                }
            });
            list.more_button(ui);
            return asked;
        });
    }

    /// The files for which somebody has to choose, with a chip for each mod that has them.
    fn undecided_card(&self, ui: &mut egui::Ui, files: &[Undecided<'_>]) -> Option<Asked>
    {
        return titled_card(ui, Icon::Help, &hints::mods::UNDECIDED_FILES, |ui| {
            let mut asked = None;
            told_line(ui, "Choose the mod that each of them is to come from.").explained(&hints::mods::UNDECIDED_FILES);
            let list = LongList::new(ui, "undecided_files", [files.len(), FILES_SHOWN]);
            for file in files.iter().take(list.shown(ui))
            {
                ui.label(theme::strong(ui, file.file, theme::SMALL_SIZE)).explained(file.why.named(file.file));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for id in &file.mods
                    {
                        let is_chosen = file.chosen == Some(id.as_str());
                        let name = self.title_of_mod(id);
                        let now = if is_chosen { "It is chosen, and a click takes that back" } else { "" };
                        if Chip::new(&name, is_chosen).show(ui).explained(hints::mods::USE_PROVIDER.named(name.as_str()).now(now)).clicked()
                        {
                            asked = Some(if is_chosen { Asked::Clear(file.file.to_string()) } else { Asked::Choose([file.file.to_string(), id.clone()]) });
                        }
                    }
                });
            }
            list.more_button(ui);
            return asked;
        });
    }
}
