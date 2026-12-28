//! The state of the mods and of the game on the Overview, and what of it wants
//! to be looked at.

use eframe::egui::{self, Align, CornerRadius, Layout, Sense, pos2, vec2};
use super::super::super::state::UiTab;
use super::super::super::widgets::selected_profile_entries;
use super::super::super::window::ManagerWindow;
use super::super::cards::{card, heading};
use super::super::compact_text::plainly;
use super::super::icons::{ICON_SIDE, Icon, Weight, labeled_button};
use super::{findings_to_mend, needs_of_later_mods};
use crate::prelude::{Finding, Severity};
use crate::theme::{self, colors};

const LINE_HEIGHT: f32 = 27.0;

/// The heading of a card, up to its first line.
const HEADING: f32 = 27.0;

/// What the edges of a card take from its height.
pub(super) const CARD_EDGE: f32 = 30.0;

/// A card with two lines of words and its buttons beside them.
const LOW_CARD_ROW: f32 = 38.0;
pub(super) const LOW_CARD: f32 = LOW_CARD_ROW + CARD_EDGE;

/// So many notices are told at first; one more takes no more room than the line
/// that would say so.
const NOTICES_TOLD: usize = 2;

/// Something that wants to be looked at, and the page where that is done.
#[derive(Debug, PartialEq)]
pub(super) struct Notice
{
    text: String,
    /// What else is known of it, for whoever points at it.
    about: String,
    tab: UiTab,
    /// The one that the page opens, by its id.
    finding: Option<String>,
    weight: NoticeWeight,
}

impl Notice
{
    fn new(text: String, tab: UiTab, weight: NoticeWeight) -> Self
    {
        return Self { text, about: String::new(), tab, finding: None, weight };
    }

    fn of(finding: &Finding) -> Self
    {
        let weight = if finding.severity == Severity::Error { NoticeWeight::Error } else { NoticeWeight::Warning };
        return Self { about: plainly(&finding.detail), finding: Some(finding.id.clone()), ..Self::new(plainly(&finding.title), UiTab::Health, weight) };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoticeWeight
{
    Error,
    Warning,
    /// Good to know, and nothing is wrong.
    Hint,
}

/// `1 mod has` or `4 mods have`: the count with the words that fit it.
fn counted(count: usize, one: &str, several: &str) -> String
{
    return if count == 1 { format!("1 {one}") } else { format!("{count} {several}") };
}

fn notices_told(count: usize, is_unfolded: bool) -> usize
{
    return if is_unfolded || count <= NOTICES_TOLD.saturating_add(1) { count } else { NOTICES_TOLD };
}

/// How tall the card with so many notices is before it is unfolded, so that the card
/// beside it can end with it.
pub(super) fn attention_height(notices: usize) -> f32
{
    // The line that says how many more there are is as tall as one of them.
    let lines = notices.clamp(1, NOTICES_TOLD.saturating_add(1));
    // cast: allow there are three at the most
    return HEADING + LINE_HEIGHT * lines as f32 + CARD_EDGE;
}

/// A low card: what it is about, a line about that, and its buttons at the end.
fn low_card(ui: &mut egui::Ui, icon: Icon, name: &str, about: egui::RichText, hint: &str, buttons: impl FnOnce(&mut egui::Ui))
{
    card(ui, |ui| {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), LOW_CARD_ROW), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_height(LOW_CARD_ROW);
            let accent = colors(ui).accent;
            icon.show(ui, ICON_SIDE, accent);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                buttons(ui);
                ui.add_space(4.0);
                let words = egui::UiBuilder::new().max_rect(ui.available_rect_before_wrap()).layout(Layout::top_down(Align::Min));
                let mut words = ui.new_child(words);
                words.spacing_mut().item_spacing.y = 1.0;
                words.add(egui::Label::new(theme::strong(&words, name, theme::BODY_SIZE)).truncate());
                words.add(egui::Label::new(about).truncate()).on_hover_text(hint);
            });
        });
    });
}

impl ManagerWindow
{
    /// What the last health check found: each error, each warning that can be mended
    /// here, and the other warnings, all by their names.
    fn health_notices(&self) -> Vec<Notice>
    {
        let named = |text: String, weight: NoticeWeight| return Notice::new(text, UiTab::Health, weight);
        let mut notices: Vec<Notice> = findings_to_mend(self).into_iter().map(Notice::of).collect();
        let for_mods = needs_of_later_mods(self);
        let is_other = |finding: &&Finding| {
            let is_told_apart = for_mods.iter().any(|need| return std::ptr::eq(*need, *finding));
            return finding.severity == Severity::Warning && !finding.suppressed && finding.install_from.is_none() && !is_told_apart;
        };
        notices.extend(self.doctor.iter().flat_map(|report| return report.findings.iter()).filter(is_other).map(Notice::of));
        if self.health_check.failure().is_some()
        {
            notices.push(named("The game could not be checked".to_string(), NoticeWeight::Error));
        }
        if !for_mods.is_empty()
        {
            let things = counted(for_mods.len(), "thing", "things");
            notices.push(named(format!("{things} to set up before the first mod"), NoticeWeight::Hint));
        }
        return notices;
    }

    /// What is not as it should be, each with the page that mends it.
    pub(super) fn notices(&self) -> Vec<Notice>
    {
        let newer = self.content.updates.as_ref().map_or(0, |badges| return badges.values().filter(|badge| return badge.own).count());
        let has_run_failed = self.every_run().pop().is_some_and(|run| return run.has_failed);
        let told = [
            (has_run_failed, "The last run ended with an error".to_string(), UiTab::Telemetry),
            (!self.pending_runs.is_empty(), counted(self.pending_runs.len(), "run to clean up", "runs to clean up"), UiTab::Run),
            (
                !self.readme_proposals.is_empty(),
                counted(self.readme_proposals.len(), "import waits for your answer", "imports wait for your answer"),
                UiTab::Import,
            ),
            (newer > 0, counted(newer, "mod has a newer version", "mods have a newer version"), UiTab::Content),
            (
                self.telemetry.failed_launches > 0,
                counted(self.telemetry.failed_launches, "launch failed", "launches failed"),
                UiTab::Telemetry,
            ),
            (
                self.telemetry.missing_sources > 0,
                counted(self.telemetry.missing_sources, "file was missing in a run", "files were missing in runs"),
                UiTab::Telemetry,
            ),
        ];
        let others = told.into_iter().filter(|(is_told, _, _)| return *is_told).map(|(_, text, tab)| return Notice::new(text, tab, NoticeWeight::Warning));
        // The health check knows of the last run too, which is told only once.
        let is_told_below = |notice: &Notice| return has_run_failed && notice.finding.as_deref().is_some_and(|id| return id.starts_with("run."));
        return self.health_notices().into_iter().filter(|notice| return !is_told_below(notice)).chain(others).collect();
    }

    /// What wants to be looked at, on a card that is at least so tall.
    pub(super) fn attention_card(&mut self, ui: &mut egui::Ui, least: f32, notices: &[Notice])
    {
        let unfolded = ui.id().with("all-notices");
        let is_unfolded = ui.data(|data| return data.get_temp(unfolded).unwrap_or(false));
        let told = notices_told(notices.len(), is_unfolded);
        card(ui, |ui| {
            ui.set_min_height((least - CARD_EDGE).max(0.0));
            let heading_at = ui.cursor().top();
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.horizontal(|ui| heading(ui, Icon::Health, "What needs you"));
            ui.add_space(HEADING - (ui.cursor().top() - heading_at));
            if self.doctor.is_none() && self.health_check.is_running()
            {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(ICON_SIDE));
                    ui.label(theme::muted(ui, "Looking at the game, its mods and its saves"));
                });
            }
            else if notices.is_empty()
            {
                ui.horizontal(|ui| {
                    let done = colors(ui).done;
                    Icon::Check.show(ui, ICON_SIDE, done);
                    ui.label("Nothing. Everything is as it should be.");
                });
            }
            for notice in notices.iter().take(told)
            {
                if notice_line(ui, notice).clicked()
                {
                    match &notice.finding
                    {
                        Some(finding) => self.open_finding(finding),
                        None => self.tab = notice.tab,
                    }
                }
            }
            let others = notices.len().saturating_sub(told);
            if others > 0 && ui.link(format!("{others} more")).clicked()
            {
                ui.data_mut(|data| data.insert_temp(unfolded, true));
            }
        });
    }

    /// How many mods the profile is played with.
    pub(super) fn mods_card(&mut self, ui: &mut egui::Ui)
    {
        let entries = selected_profile_entries(&self.state, &self.selected_profile);
        let on = entries.iter().filter(|entry| return entry.enabled).count();
        let has_mods = !self.state.mods.is_empty();
        let (name, about) = if has_mods
        {
            let profile = self.profile_label(&self.selected_profile);
            (format!("{on} of {} mods on", entries.len()), format!("{profile}, {} in the library", self.state.mods.len()))
        }
        else
        {
            ("No mods yet".to_string(), "Drop a package on the window, or choose one".to_string())
        };
        let told = theme::muted(ui, about.as_str());
        let mut asked = None;
        low_card(ui, Icon::Content, &name, told, &about, |ui| {
            if labeled_button(ui, Icon::Import, "Import a mod", Weight::Plain).on_hover_text("You see where its files go before anything is changed").clicked()
            {
                asked = Some(UiTab::Import);
            }
            if has_mods && labeled_button(ui, Icon::Content, "Order the mods", Weight::Plain).clicked()
            {
                asked = Some(UiTab::Content);
            }
        });
        self.tab = asked.unwrap_or(self.tab);
    }

    /// The install, as its package knows it.
    pub(super) fn game_card(&mut self, ui: &mut egui::Ui)
    {
        let context = crate::game::GameContext::resolve(&self.game_root());
        let (name, about, root) = match &context.install
        {
            Some(install) =>
            {
                // A game with one version has nothing to tell by the name of it.
                let versions = install.variants.iter().map(|variant| return &variant.display_name).filter(|name| return **name != install.display_name);
                let episodes = install.variants.iter().flat_map(|variant| return &variant.episodes);
                let known: Vec<&str> = versions.chain(episodes).map(String::as_str).collect();
                let told = if known.is_empty() { install.root.clone() } else { known.join(", ") };
                (install.display_name.clone(), theme::muted(ui, told), install.root.clone())
            }
            None =>
            {
                let told = context.ambiguity_error().map_or_else(|| return "No game that a package knows is in this folder.".to_string(), |err| return err.to_string());
                ("Game".to_string(), egui::RichText::new(&told).size(theme::SMALL_SIZE).color(colors(ui).warning), told)
            }
        };
        let mut is_asked = false;
        low_card(ui, Icon::Game, &name, about, &root, |ui| {
            is_asked = labeled_button(ui, Icon::Game, "All about the game", Weight::Plain)
                .on_hover_text("Its folders, how mods get into it, and other copies of it")
                .clicked();
        });
        if is_asked
        {
            self.tab = UiTab::Game;
        }
    }
}

/// A line that leads to the page where the notice is dealt with.
fn notice_line(ui: &mut egui::Ui, notice: &Notice) -> egui::Response
{
    let text = notice.text.as_str();
    let (line, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Link, true, text));
    let colors = colors(ui);
    let is_near = response.hovered() || response.has_focus();
    if is_near
    {
        ui.painter().rect_filled(line.expand2(vec2(6.0, 0.0)), CornerRadius::same(theme::CONTROL_CORNER), colors.hovered);
    }
    let middle = line.center().y;
    let (icon, ink) = match notice.weight
    {
        NoticeWeight::Error => (Icon::Warning, colors.danger),
        NoticeWeight::Warning => (Icon::Warning, colors.warning),
        NoticeWeight::Hint => (Icon::Import, colors.accent),
    };
    icon.paint(ui.painter(), pos2(line.left() + ICON_SIDE / 2.0, middle), ICON_SIDE, ink);
    let words = egui::Rect::from_min_max(pos2(line.left() + ICON_SIDE + 9.0, line.top()), pos2(line.right() - ICON_SIDE, line.bottom()));
    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(words).layout(Layout::left_to_right(Align::Center)));
    side.add(egui::Label::new(text).truncate().selectable(false));
    let ink = if is_near { colors.text } else { colors.faint };
    Icon::ChevronRight.paint(ui.painter(), pos2(line.right() - ICON_SIDE / 2.0, middle), ICON_SIDE, ink);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    return if notice.about.is_empty() { response } else { response.on_hover_text(notice.about.as_str()) };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::next_step::tests::{finding, window_with_mod};
    use crate::prelude::{FixtureValue, collect_doctor_report};
    use crate::window::PlayedRun;

    #[test]
    fn a_line_that_says_more_never_stands_for_a_single_notice()
    {
        assert_eq!([0, 1, 2, 3, 4, 9].map(|count| return notices_told(count, false)), [0, 1, 2, 3, 2, 2]);
        assert_eq!(notices_told(9, true), 9);
    }

    #[test]
    fn a_run_that_failed_is_told_once()
    {
        let mut window = window_with_mod("notices-failed-run", true);
        let mut report = collect_doctor_report(&window.game_root()).fixture("the game is checked");
        report.findings = vec![finding("run.failed", Severity::Warning, None), finding("another", Severity::Warning, None)];
        window.doctor = Some(report);
        let told = |window: &ManagerWindow| return window.notices().into_iter().map(|notice| return notice.text).collect::<Vec<String>>();
        assert_eq!(told(&window), ["run.failed", "another"], "nothing else knows of the run");
        window.telemetry.runs = vec![PlayedRun { created_unix: 1, profile: String::new(), lasted: Some(60), has_failed: true, told: String::new(), is_now: false }];
        assert_eq!(told(&window), ["another", "The last run ended with an error"]);
        std::fs::remove_dir_all(window.game_root()).fixture("remove the game folder");
    }

    #[test]
    fn the_card_beside_the_notices_grows_with_them_up_to_three()
    {
        assert_eq!(attention_height(0), attention_height(1));
        assert!(attention_height(3) > attention_height(2));
        assert_eq!(attention_height(3), attention_height(9));
    }

    #[test]
    fn what_only_mods_need_is_a_hint_until_a_mod_is_on()
    {
        for has_mod_on in [false, true]
        {
            let mut window = window_with_mod(&format!("notices-mod-on-{has_mod_on}"), has_mod_on);
            let mut report = collect_doctor_report(&window.game_root()).fixture("the game is checked");
            let mut loader = finding("no loader", Severity::Error, None);
            loader.category = "bootstrap".to_string();
            report.findings = vec![loader, finding("a warning", Severity::Warning, None)];
            window.doctor = Some(report);
            let told: Vec<(String, NoticeWeight)> = window.health_notices().into_iter().map(|notice| return (notice.text, notice.weight)).collect();
            let expected = if has_mod_on
            {
                [("no loader", NoticeWeight::Error), ("a warning", NoticeWeight::Warning)]
            }
            else
            {
                [("a warning", NoticeWeight::Warning), ("1 thing to set up before the first mod", NoticeWeight::Hint)]
            };
            assert_eq!(told, expected.map(|(text, weight)| return (text.to_string(), weight)));
            std::fs::remove_dir_all(window.game_root()).fixture("remove the game folder");
        }
    }
}
