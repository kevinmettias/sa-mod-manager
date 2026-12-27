//! The files a mod shares with other mods that are on: which mod wins each, and
//! how to keep this mod's values where another one wins.

use eframe::egui::{self, Color32};
use super::super::super::window::ManagerWindow;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::{Figure, ListLine, LongList, figure_tiles, list_lines, titled_card, told};
use super::{ContentEntry, ProviderDifference, is_documentation_target, key_value_of_line, pair_lines_by_key, protected_target_kind_for_context};
use crate::theme::colors;

/// How many lines of one file are compared before the rest is left out.
const COMPARED_LINES: usize = 40;

/// How many files the list shows before somebody asks for all of them.
const FIRST_FILES: usize = 60;

/// How a file that several mods bring stands for this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing
{
    Won,
    Lost,
    Undecided,
    /// The game's own, which no mod replaces.
    Protected,
    /// A text that nothing reads.
    Text,
}

/// What a line of the list asks for.
enum Ask
{
    KeepMine(String),
    Compare(String),
}

/// A value of this mod to keep: the file, the line, and the section it is in.
struct WantedLine
{
    target: String,
    line: String,
    section: Option<String>,
}

/// The files that `id` brings and another mod that is on brings too.
pub(super) fn shared_files<'a>(entries: &'a [ContentEntry], id: &'a str) -> impl Iterator<Item = &'a ContentEntry>
{
    return entries.iter().filter(move |entry| return entry.is_conflict() && entry.providers.iter().any(|provider| return provider == id));
}

impl ManagerWindow
{
    pub(super) fn mod_details_conflicts_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(index) = &self.content.index else
        {
            let mut is_wanted = false;
            titled_card(ui, Icon::Content, "Not compared yet", |ui| {
                told(ui, "The files of every mod that is on are read once, to see which mods bring the same file.");
                is_wanted = labeled_button(ui, Icon::Reload, "Compare them", Weight::Main).clicked();
            });
            if is_wanted
            {
                self.rescan_content();
            }
            return;
        };
        // The winner of each is the one a run copies: a choice of the user or a
        // rule of the game can beat the order of the mods.
        let context = crate::game::GameContext::resolve(&self.game_root());
        let shared: Vec<(&ContentEntry, Standing)> = shared_files(&index.entries, id)
            .map(|entry| {
                let is_protected = protected_target_kind_for_context(Some(&context), &entry.target).is_some();
                return (entry, standing(entry, id, is_protected));
            })
            .collect();
        if shared.is_empty()
        {
            titled_card(ui, Icon::Check, "Nothing in the way", |ui| told(ui, "No other mod that is on brings a file of this one."));
            return;
        }
        let count = |wanted: Standing| return shared.iter().filter(|(_, standing)| return *standing == wanted).count();
        let [won, lost, undecided] = [Standing::Won, Standing::Lost, Standing::Undecided].map(count);
        let [done, warning] = [colors(ui).done, colors(ui).warning];
        figure_tiles(ui, &[
            Figure::new("Shared files", shared.len()),
            Figure::new("Won by this mod", won).colored_if(won > 0, done),
            Figure::new("Won by another", lost).colored_if(lost > 0, warning),
            Figure::new("Not decided", undecided).colored_if(undecided > 0, warning),
        ]);
        if lost > 0
        {
            told(ui, "Where another mod wins, put this one further down in the list to win the whole file, or keep only its own values.");
        }
        let compared = self.mod_info.as_ref().and_then(|details| return details.conflict_preview.as_ref());
        let mut is_left = false;
        let mut kept = None;
        if let Some((target, differences)) = compared
        {
            (kept, is_left) = compared_values(ui, target, differences);
        }
        let mut asked = None;
        titled_card(ui, Icon::Content, "The files", |ui| {
            let list = LongList::new(ui, "shared_files", [shared.len(), FIRST_FILES]);
            list_lines(ui, |ui| {
                for (entry, standing) in shared.iter().take(list.shown(ui))
                {
                    let winner = entry.deployed_winner().map(|winner| return self.mod_display(winner).title);
                    asked = shared_line(ui, entry, *standing, winner.as_deref()).or(asked.take());
                }
            });
            list.more_button(ui);
        });
        if is_left && let Some(details) = self.mod_info.as_mut()
        {
            details.conflict_preview = None;
        }
        match asked
        {
            Some(Ask::KeepMine(target)) => self.keep_conflict_values(id, &target),
            Some(Ask::Compare(target)) => self.load_conflict_values(id, &target),
            None =>
            {}
        }
        if let Some(kept) = kept
        {
            self.keep_conflict_line(&kept.target, &kept.line, kept.section.as_deref());
        }
    }
}

fn standing(entry: &ContentEntry, id: &str, is_protected: bool) -> Standing
{
    if is_protected
    {
        return Standing::Protected;
    }
    if is_documentation_target(&entry.target)
    {
        return Standing::Text;
    }
    return match entry.deployed_winner()
    {
        None => Standing::Undecided,
        Some(winner) if winner == id => Standing::Won,
        Some(_) => Standing::Lost,
    };
}

fn shared_line(ui: &mut egui::Ui, entry: &ContentEntry, standing: Standing, winner: Option<&str>) -> Option<Ask>
{
    let colors = colors(ui);
    let winner = winner.unwrap_or("nobody");
    let (icon, color, words): (Icon, Color32, String) = match standing
    {
        Standing::Won => (Icon::Check, colors.done, "This mod wins".to_string()),
        Standing::Lost => (Icon::Warning, colors.warning, format!("{winner} wins")),
        Standing::Undecided => (Icon::Warning, colors.warning, "Nobody wins, because the choice for it leaves all of them out".to_string()),
        Standing::Protected => (Icon::EyeOff, colors.faint, "Belongs to the game, so no mod replaces it".to_string()),
        Standing::Text => (Icon::EyeOff, colors.faint, "Only a text about a mod".to_string()),
    };
    let (folder, name) = entry.target.rsplit_once('/').unwrap_or(("", &entry.target));
    let about = if folder.is_empty() { words } else { format!("{words}  ·  {folder}") };
    let mut asked = None;
    let line = ListLine { icon, color, title: name, told: &about, is_chosen: false };
    let response = line.show(ui, |ui| {
        // Only where another mod wins is there a value to keep.
        if !matches!(standing, Standing::Lost | Standing::Undecided)
        {
            return;
        }
        let hint = "Write the values of this mod over the winner's, each time the profile is started";
        if labeled_button(ui, Icon::Flag, "Keep mine", Weight::Plain).on_hover_text(hint).clicked()
        {
            asked = Some(Ask::KeepMine(entry.target.clone()));
        }
        if labeled_button(ui, Icon::Eye, "Compare", Weight::Plain).on_hover_text("Show which values differ").clicked()
        {
            asked = Some(Ask::Compare(entry.target.clone()));
        }
    });
    response.on_hover_text(format!("{}\nBrought by {}", entry.target, entry.providers.join(", ")));
    return asked;
}

/// The values this mod sets in one file and the winner sets otherwise. Gives the
/// line to keep, and whether the card is to go.
fn compared_values(ui: &mut egui::Ui, target: &str, differences: &[ProviderDifference]) -> (Option<WantedLine>, bool)
{
    let mut kept = None;
    let mut is_left = false;
    titled_card(ui, Icon::Eye, target, |ui| {
        let pairs: Vec<_> = differences
            .iter()
            .flat_map(|difference| return pair_lines_by_key(&difference.winner_lines, &difference.loser_lines))
            .filter_map(|pair| return pair.winner.zip(pair.loser))
            .collect();
        if pairs.is_empty()
        {
            let is_same = !differences.is_empty() && differences.iter().all(|difference| return difference.comparison == "identical");
            told(ui, if is_same { "Both files are the same, so there is nothing to keep." } else { "No value is set by both, so there is nothing to keep line by line." });
        }
        list_lines(ui, |ui| {
            for (winner, own) in pairs.iter().take(COMPARED_LINES)
            {
                let key = key_value_of_line(&own.text).map_or_else(|| return own.text.trim().to_string(), |(key, _)| return key);
                let name = own.section.as_ref().map_or_else(|| return key.clone(), |section| return format!("[{section}] {key}"));
                let about = format!("Now: {}  ·  Of this mod: {}", winner.text.trim(), own.text.trim());
                let line = ListLine { icon: Icon::Edit, color: colors(ui).muted, title: &name, told: &about, is_chosen: false };
                let response = line.show(ui, |ui| {
                    if labeled_button(ui, Icon::Flag, "Keep mine", Weight::Plain).on_hover_text("Keep only this value of this mod").clicked()
                    {
                        kept = Some(WantedLine { target: target.to_string(), line: own.text.clone(), section: own.section.clone() });
                    }
                });
                response.on_hover_text(format!("Line {} of the winner, line {} of this mod", winner.line, own.line));
            }
        });
        ui.horizontal(|ui| {
            is_left = icon_button(ui, Icon::ChevronUp, "Close the comparison").clicked();
            let left_out = pairs.len().saturating_sub(COMPARED_LINES);
            if left_out > 0
            {
                told(ui, &format!("{left_out} more values are not shown here; the command `conflicts --diff` has all of them."));
            }
        });
    });
    return (kept, is_left);
}
