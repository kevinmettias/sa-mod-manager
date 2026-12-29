//! Whether a profile is finished: what has to be in order before somebody calls it that.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::chips::badge;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{ListLine, list_lines, told};
use crate::theme::{self, colors};

/// These ask about the manager and not about the profile. The command lists them.
const ABOUT_THE_MANAGER: [&str; 2] = ["fixtures", "unsupported"];

/// So much of what an answer goes by is named in its hint.
const NAMED_IN_HINT: usize = 6;

/// How an answer is told.
struct Answer
{
    /// The one with the lowest number is looked at first.
    rank: u8,
    icon: Icon,
    word: &'static str,
    /// After a count: `3 to look at`.
    counted: &'static str,
    sentence: &'static str,
}

const BLOCKED: Answer = Answer { rank: 0, icon: Icon::Close, word: "In the way", counted: "in the way", sentence: "It keeps the profile from being finished." };
const ATTENTION: Answer = Answer { rank: 1, icon: Icon::Warning, word: "Look at it", counted: "to look at", sentence: "You should look at it." };
const UNKNOWN: Answer = Answer { rank: 2, icon: Icon::Clock, word: "Not known yet", counted: "not known yet", sentence: "There is not enough to go by yet." };
const YOURS: Answer = Answer { rank: 3, icon: Icon::Flag, word: "Yours to judge", counted: "for you to judge", sentence: "Only a person can judge it." };
const IN_ORDER: Answer = Answer { rank: 4, icon: Icon::Check, word: "In order", counted: "in order", sentence: "It is in order." };
const ANSWERS: [&Answer; 5] = [&BLOCKED, &ATTENTION, &UNKNOWN, &YOURS, &IN_ORDER];

fn answer(status: &str) -> &'static Answer
{
    return match status
    {
        "ok" => &IN_ORDER,
        "attention" => &ATTENTION,
        "blocked" => &BLOCKED,
        "manual" => &YOURS,
        _ => &UNKNOWN,
    };
}

/// `1 to look at, 10 in order`: how many answers there are of each kind, the pressing
/// ones first.
fn in_figures(statuses: &[&str]) -> String
{
    let counts = ANSWERS.iter().filter_map(|kind| {
        let count = statuses.iter().filter(|status| return answer(status).rank == kind.rank).count();
        return (count > 0).then(|| return format!("{count} {}", kind.counted));
    });
    return counts.collect::<Vec<_>>().join(", ");
}

impl ManagerWindow
{
    pub(in crate::views) fn completion_gate_panel(&mut self, ui: &mut egui::Ui)
    {
        let game_root = self.game_root();
        self.profile_check.follow(ui.ctx(), &game_root, &self.selected_profile);
        let report = self.profile_check.report.clone();
        let is_running = self.profile_check.is_running();
        let mut items: Vec<_> = report.iter().flat_map(|report| return report.items.iter()).filter(|item| return !ABOUT_THE_MANAGER.contains(&item.id.as_str())).collect();
        items.sort_by_key(|item| return answer(item.status.label()).rank);
        let statuses: Vec<&str> = items.iter().map(|item| return item.status.label()).collect();
        ui.horizontal(|ui| {
            if report.is_some()
            {
                let figures = in_figures(&statuses);
                ui.label(theme::strong(ui, figures.as_str(), theme::BODY_SIZE)).explained(hints::health::GATE_SUMMARY.named(figures.as_str()));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if is_running
                {
                    ui.spinner().explained(hints::health::MEASURE.now("The profile is being gone through"));
                }
                else if labeled_button(ui, Icon::Reload, hints::health::MEASURE.name, Weight::Plain).explained(&hints::health::MEASURE).clicked()
                {
                    self.profile_check.again();
                }
            });
        });
        if let Some(error) = &self.profile_check.error
        {
            told(ui, &format!("The profile could not be gone through: {error}"));
        }
        else if report.is_none()
        {
            told(ui, "Mods, saves and the last runs are being looked at…");
        }
        list_lines(ui, |ui| {
            for item in items
            {
                let answer = answer(item.status.label());
                let color = match answer.rank
                {
                    0 => colors(ui).danger,
                    1 => colors(ui).warning,
                    4 => colors(ui).done,
                    _ => colors(ui).muted,
                };
                let line = ListLine { icon: answer.icon, color, title: &item.title, told: &item.detail, is_chosen: false };
                let mut is_on_badge = false;
                let response = line.show(ui, |ui| {
                    let said = hints::health::GATE_STATUS.named(answer.word).now(answer.sentence);
                    is_on_badge = badge(ui, answer.word, color).explained(said).contains_pointer();
                });
                // Of two hints for one place the first would never be seen.
                if !is_on_badge
                {
                    let found = std::iter::once(&item.detail).chain(item.evidence.iter().take(NAMED_IN_HINT));
                    response.explained(hints::health::GATE_ITEM.named(&item.title).now(found.map(String::as_str).collect::<Vec<_>>().join("\n")));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn what_is_pressing_is_counted_first_and_what_is_not_there_is_left_out()
    {
        assert_eq!(in_figures(&["ok", "ok", "attention", "manual"]), "1 to look at, 1 for you to judge, 2 in order");
        assert_eq!(in_figures(&["ok", "blocked"]), "1 in the way, 1 in order");
        assert_eq!(in_figures(&["something new"]), "1 not known yet");
    }
}
