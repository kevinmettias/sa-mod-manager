//! The Overview: what to do next, how far the save is, and what the mods and
//! the game need.

use std::cell::Cell;
use eframe::egui;
use super::super::window::{ManagerWindow, PendingRunStatus};
use super::super::widgets::selected_profile_entries;
use super::cards::CARD_GAP;
use super::hint::Explained;
use super::hints;
use super::map_view::land_around::LandCard;
use super::page_columns::{PageColumn, columns_from};
use super::page_parts::page_head;
use crate::prelude::{Finding, Severity};
use crate::theme;

mod next_step;
mod play_figures;
mod progress_card;
mod progress_outline;
mod state_cards;
mod step_ground;

use self::state_cards::{LOW_CARD, attention_height};

/// The least the narrowest column takes: of two beside each other, and of three.
const LEAST_OF_TWO: f32 = 355.0;
const LEAST_OF_THREE: f32 = 450.0;

/// The columns with the map take more of the width than those with a list.
const SHARE_OF_MAP: f32 = 1.4;

/// What the map takes of a page on which nothing stands beside it.
const MAP_OF_PAGE: f32 = 0.6;

/// How tall the first card is where the page is wide, which shows the picture of the game.
const PICTURE_CARD: f32 = 160.0;

/// How many kinds of things to do next are listed, and how many where the page
/// is tall. The map names no more than these.
const KINDS: usize = 8;
const MOST_KINDS: usize = 14;

/// The line of a kind, and what else the card with them takes.
const KIND_HEIGHT: f32 = 48.0;
const AROUND_KINDS: f32 = 130.0;

/// How many kinds are listed on a card that may be so tall.
fn kinds_in(room: f32) -> usize
{
    // cast: allow a card holds a handful of lines, and a negative room counts as none
    return (((room - AROUND_KINDS) / KIND_HEIGHT) as usize).clamp(KINDS, MOST_KINDS);
}

impl ManagerWindow
{
    pub(crate) fn home_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        if !self.state.has_game_program && !has_cleanable_pending_run(self)
        {
            self.choose_a_game(ui);
            return;
        }
        let top = ui.cursor().top();
        // The list says anew what the pointer is on.
        self.map_panel.pointed = None;
        // The card with the picture of the game is the heading of this page.
        let page = ui.available_width();
        // What stands beside a card may be as tall as it is; below it, it need not.
        let is_beside = |ui: &egui::Ui| return ui.available_width() < page - CARD_GAP;
        let drawn = Cell::new(0.0_f32);
        let notices = self.notices();
        self.next_step_card(ui, if page >= LEAST_OF_TWO * 2.0 + CARD_GAP { PICTURE_CARD } else { 0.0 });
        // What needs the user stands above the map, or where all is below each other, first.
        let attention = |window: &mut Self, ui: &mut egui::Ui, is_here: bool| {
            if notices.is_empty() || !is_here
            {
                return 0.0;
            }
            return height_of(ui, |ui| window.attention_card(ui, &notices)) + CARD_GAP;
        };
        // Measured from the top of the page, so that scrolling changes nothing.
        let height = ui.clip_rect().height();
        let left_over = height - (ui.cursor().top() - top);
        let low_cards = (LOW_CARD + CARD_GAP) * 2.0;
        let is_wide = page >= LEAST_OF_THREE * (2.0 + SHARE_OF_MAP) + CARD_GAP * 2.0 && self.knows_what_is_next();
        let needs = if notices.is_empty() { 0.0 } else { attention_height(notices.len()) + CARD_GAP };
        let kinds = if is_wide { kinds_in(left_over - low_cards - needs) } else { KINDS };
        let places = self.nearest_to_do(kinds);
        let progress = |share: f32| {
            return PageColumn::new(share, |window, ui| {
                let least = if is_beside(ui) { left_over } else { 0.0 };
                attention(window, ui, !is_beside(ui));
                drawn.set(height_of(ui, |ui| window.progress_card(ui, least)));
            });
        };
        // The card of the map leaves a gap below itself, so one is not taken off.
        let map_above = |window: &mut Self, ui: &mut egui::Ui, below: f32| {
            let room = if is_beside(ui) { drawn.get().max(left_over) - below + CARD_GAP } else { height * MAP_OF_PAGE };
            let land = LandCard { room, title: window.title_of_way(), places: &places, has_stops_beside: is_wide };
            window.land_around(ui, land);
        };
        if is_wide
        {
            let next = PageColumn::new(1.0, |window, ui| {
                attention(window, ui, is_beside(ui));
                window.next_up(ui, kinds);
                window.mods_card(ui);
                window.game_card(ui);
            });
            columns_from(LEAST_OF_THREE, ui, self, [progress(1.0), next, PageColumn::new(SHARE_OF_MAP, |window, ui| map_above(window, ui, 0.0))]);
        }
        else
        {
            let state = PageColumn::new(SHARE_OF_MAP, |window, ui| {
                let above = attention(window, ui, is_beside(ui));
                map_above(window, ui, low_cards + above);
                window.mods_card(ui);
                window.game_card(ui);
            });
            columns_from(LEAST_OF_TWO, ui, self, [progress(1.0), state]);
        }
    }
}

impl ManagerWindow
{
    /// What the page is without a game: the way to one.
    fn choose_a_game(&mut self, ui: &mut egui::Ui)
    {
        let folder = self.inputs.game_root.trim().to_string();
        page_head(ui, &hints::overview::CHOOSE_GAME, "The supported games on this computer. A click opens one", |_| {});
        self.games_shelf(ui);
        if !folder.is_empty()
        {
            let words = theme::muted(ui, format!("No supported game is in {folder}."));
            ui.add(egui::Label::new(words).wrap()).explained(&hints::overview::NO_GAME_HERE);
        }
    }
}

/// How tall that is which is drawn here.
fn height_of(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui)) -> f32
{
    return ui.scope(draw).response.rect.height();
}

pub(super) fn has_cleanable_pending_run(ui_state: &ManagerWindow) -> bool
{
    return ui_state.pending_runs.iter().any(|record| return record.status != PendingRunStatus::Running);
}

/// What the last health check found, without what the user does not want to hear of.
fn told_findings(ui_state: &ManagerWindow) -> impl Iterator<Item = &Finding>
{
    return ui_state.doctor.iter().flat_map(|report| return report.findings.iter()).filter(|finding| return !finding.suppressed);
}

/// What mods need and this game does not have, as long as no mod is on: nothing
/// that keeps the user from playing, but good to know before the first mod.
pub(super) fn needs_of_later_mods(ui_state: &ManagerWindow) -> Vec<&Finding>
{
    if enabled_profile_count(ui_state) > 0
    {
        return Vec::new();
    }
    return told_findings(ui_state).filter(|finding| return finding.severity != Severity::Info && finding.is_need_of_mods()).collect();
}

/// What the last health check found that can keep something from working: each
/// error, and then each warning that can be mended here.
pub(super) fn findings_to_mend(ui_state: &ManagerWindow) -> Vec<&Finding>
{
    let has_mods_on = enabled_profile_count(ui_state) > 0;
    let told = told_findings(ui_state).filter(|finding| return has_mods_on || !finding.is_need_of_mods());
    let is_error = |finding: &&Finding| return finding.severity == Severity::Error;
    let (mut errors, others): (Vec<&Finding>, Vec<&Finding>) = told.partition(is_error);
    errors.extend(others.into_iter().filter(|finding| return finding.severity == Severity::Warning && finding.install_from.is_some()));
    return errors;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WorkflowStatus
{
    /// The game can be played, with or without mods.
    Ready,
    /// It can be played, and something should be looked at before that.
    Review,
    /// There is no game to play in this folder.
    Waiting,
}

pub(super) fn readiness_label(ui_state: &ManagerWindow) -> &'static str
{
    if ui_state.is_game_running()
    {
        return "Game running";
    }
    if ui_state.is_first_check_running()
    {
        return "Checking the game";
    }
    return match run_status(ui_state)
    {
        WorkflowStatus::Ready => "Ready",
        WorkflowStatus::Review => "Needs a look",
        WorkflowStatus::Waiting => "No game found",
    };
}

pub(super) fn run_status(ui_state: &ManagerWindow) -> WorkflowStatus
{
    return if !ui_state.state.has_game_program
    {
        WorkflowStatus::Waiting
    }
    else if has_cleanable_pending_run(ui_state) || !findings_to_mend(ui_state).is_empty()
    {
        WorkflowStatus::Review
    }
    else
    {
        WorkflowStatus::Ready
    };
}

pub(super) fn enabled_profile_count(ui_state: &ManagerWindow) -> usize
{
    let entries = selected_profile_entries(&ui_state.state, &ui_state.selected_profile);
    return entries.iter().filter(|entry| return entry.enabled).count();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_tall_page_lists_more_kinds_and_a_low_one_never_fewer_than_usual()
    {
        assert_eq!([-50.0, 0.0, 500.0].map(kinds_in), [KINDS; 3]);
        assert_eq!(kinds_in(AROUND_KINDS + KIND_HEIGHT * 10.5), 10);
        assert_eq!(kinds_in(5000.0), MOST_KINDS);
    }

    #[test]
    fn the_cards_stand_below_each_other_in_the_smallest_window_and_beside_each_other_in_a_large_one()
    {
        let root = crate::test_support::test_fixture_root("overview-sizes");
        let mut window = ManagerWindow::new(root, crate::preferences::UiPreferences::default());
        // Egui refuses a card without a height that makes sense, but only while it is tested.
        for [width, height] in [[340.0, 300.0], [540.0, 420.0], [1400.0, 850.0], [2400.0, 1300.0]]
        {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height));
            let context = egui::Context::default();
            let mut used = 0.0;
            let _ = context.run(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        window.home_panel(ui);
                        used = ui.min_rect().width();
                    });
                });
            });
            assert!(used <= width, "{used} of {width}");
        }
    }
}
