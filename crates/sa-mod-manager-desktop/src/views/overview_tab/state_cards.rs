//! The state of the mods and of the game on the Overview, and what of it wants
//! to be looked at.

use eframe::egui::{self, Align, CornerRadius, Layout, Sense, pos2, vec2};
use super::super::super::state::UiTab;
use super::super::super::widgets::selected_profile_entries;
use super::super::super::window::ManagerWindow;
use super::super::cards::{CARD_GAP, card, heading};
use super::super::icons::{ICON_SIDE, Icon, Weight, labeled_button};
use super::super::page_parts::fact_line;
use super::{findings_to_mend, needs_of_later_mods};
use super::super::progress_marks::{progress_bar, share_of};
use crate::prelude::{Finding, Severity};
use crate::theme::{self, colors};

const LINE_HEIGHT: f32 = 34.0;

/// Something that wants to be looked at, and the page where that is done.
#[derive(Debug, PartialEq)]
struct Notice
{
    text: String,
    tab: UiTab,
    weight: NoticeWeight,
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

impl ManagerWindow
{
    pub(super) fn state_cards(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        self.attention_card(ui);
        self.mods_card(ui);
        self.game_card(ui);
    }

    /// What the last health check found: each error and each warning that can be
    /// mended here by its name, and how many warnings there are besides.
    fn health_notices(&self) -> Vec<Notice>
    {
        let named = |text: String, weight: NoticeWeight| return Notice { text, tab: UiTab::Health, weight };
        let by_severity = |finding: &Finding| return if finding.severity == Severity::Error { NoticeWeight::Error } else { NoticeWeight::Warning };
        let mut notices: Vec<Notice> = findings_to_mend(self).into_iter().map(|finding| return named(finding.title.clone(), by_severity(finding))).collect();
        let for_mods = needs_of_later_mods(self);
        let is_other = |finding: &&Finding| {
            let is_told_apart = for_mods.iter().any(|need| return std::ptr::eq(*need, *finding));
            return finding.severity == Severity::Warning && !finding.suppressed && finding.install_from.is_none() && !is_told_apart;
        };
        let others = self.doctor.iter().flat_map(|report| return report.findings.iter()).filter(is_other).count();
        if others > 0
        {
            notices.push(named(counted(others, "warning about the game", "warnings about the game"), NoticeWeight::Warning));
        }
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
    fn notices(&self) -> Vec<Notice>
    {
        let newer = self.content.updates.as_ref().map_or(0, |badges| return badges.values().filter(|badge| return badge.own).count());
        let last_run = self.telemetry.recent_events.iter().find(|event| return event.kind == "run");
        let told = [
            (last_run.is_some_and(|run| return run.has_failed), "The last run ended badly".to_string(), UiTab::Telemetry),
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
        let others = told.into_iter().filter(|(is_told, _, _)| return *is_told).map(|(_, text, tab)| return Notice { text, tab, weight: NoticeWeight::Warning });
        return self.health_notices().into_iter().chain(others).collect();
    }

    fn attention_card(&mut self, ui: &mut egui::Ui)
    {
        let notices = self.notices();
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| heading(ui, Icon::Health, "What needs you"));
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
            for notice in &notices
            {
                if notice_line(ui, notice).clicked()
                {
                    self.tab = notice.tab;
                }
            }
        });
    }

    fn mods_card(&mut self, ui: &mut egui::Ui)
    {
        let entries = selected_profile_entries(&self.state, &self.selected_profile);
        let on = entries.iter().filter(|entry| return entry.enabled).count();
        let profile = self.profile_label(&self.selected_profile);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| heading(ui, Icon::Content, "Mods"));
            if self.state.mods.is_empty()
            {
                ui.add(egui::Label::new(theme::muted(ui, "None yet. Drop a package on the window, or choose one. You see where its files go before anything is changed.")).wrap());
                ui.add_space(4.0);
                if labeled_button(ui, Icon::Import, "Import a mod", Weight::Plain).clicked()
                {
                    self.tab = UiTab::Import;
                }
                return;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(theme::strong(ui, on.to_string(), theme::DISPLAY_SIZE));
                ui.label(egui::RichText::new(format!("of {} on in {profile}", entries.len())).color(colors(ui).muted));
            });
            progress_bar(ui, ui.available_width(), share_of(on, entries.len()));
            ui.label(theme::muted(ui, format!("{} in the library", counted(self.state.mods.len(), "mod", "mods"))));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if labeled_button(ui, Icon::Content, "Order the mods", Weight::Plain).clicked()
                {
                    self.tab = UiTab::Content;
                }
                if labeled_button(ui, Icon::Library, "Library", Weight::Plain).clicked()
                {
                    self.tab = UiTab::Mods;
                }
                if labeled_button(ui, Icon::Import, "Import", Weight::Plain).clicked()
                {
                    self.tab = UiTab::Import;
                }
            });
        });
    }

    /// The install and how its package handles it, as the commands tell it.
    fn game_card(&mut self, ui: &mut egui::Ui)
    {
        let context = crate::game::GameContext::resolve(&self.game_root());
        let mut is_asked = false;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| heading(ui, Icon::Game, "Game"));
            let Some(install) = &context.install else
            {
                let told = context.ambiguity_error().map_or_else(|| return "No game that a package knows is in this folder.".to_string(), |err| return err.to_string());
                ui.add(egui::Label::new(egui::RichText::new(told).color(colors(ui).warning)).wrap());
                return;
            };
            ui.label(theme::strong(ui, install.display_name.as_str(), theme::BODY_SIZE));
            ui.add(egui::Label::new(theme::muted(ui, install.root.as_str())).truncate()).on_hover_text(&install.root);
            for variant in &install.variants
            {
                ui.add_space(4.0);
                // A game with one version has nothing to tell by the name of it.
                if variant.display_name != install.display_name
                {
                    fact_line(ui, "Version", &variant.display_name);
                }
                if !variant.episodes.is_empty()
                {
                    fact_line(ui, "Episodes", &variant.episodes.join(", "));
                }
            }
            ui.add_space(4.0);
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
    return response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::next_step::tests::{finding, window_with_mod};
    use crate::prelude::{FixtureValue, collect_doctor_report};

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
                [("no loader", NoticeWeight::Error), ("1 warning about the game", NoticeWeight::Warning)]
            }
            else
            {
                [("1 warning about the game", NoticeWeight::Warning), ("1 thing to set up before the first mod", NoticeWeight::Hint)]
            };
            assert_eq!(told, expected.map(|(text, weight)| return (text.to_string(), weight)));
            std::fs::remove_dir_all(window.game_root()).fixture("remove the game folder");
        }
    }
}
