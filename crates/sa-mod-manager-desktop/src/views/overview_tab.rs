//! The Overview: what to do next, how far the save is, and what the mods and
//! the game need.

use eframe::egui;
use super::super::window::{ManagerWindow, PendingRunStatus};
use super::super::widgets::selected_profile_entries;
use super::cards::CARD_GAP;
use super::page_columns::{PageColumn, columns_from};
use crate::theme;

mod next_step;
mod progress_card;
mod state_cards;

/// The least each of the columns takes: two beside each other, and three.
const LEAST_OF_TWO: f32 = 355.0;
const LEAST_OF_THREE: f32 = 540.0;

/// How many kinds of things to do next are listed.
const MOST_KINDS: usize = 8;

impl ManagerWindow
{
    pub(crate) fn home_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        let top = ui.cursor().top();
        // The list says anew what the pointer is on.
        self.map_panel.pointed = None;
        ui.label(theme::strong(ui, "Overview", theme::TITLE_SIZE));
        self.next_step_card(ui);
        let progress = |share: f32| return PageColumn::new(share, |window, ui| window.progress_card(ui));
        let state = |share: f32| return PageColumn::new(share, |window, ui| window.state_cards(ui));
        let is_wide = ui.available_width() >= LEAST_OF_THREE * 3.0 + CARD_GAP * 2.0;
        if is_wide && self.knows_what_is_next()
        {
            let next = PageColumn::new(1.0, |window, ui| window.next_up(ui, MOST_KINDS));
            columns_from(LEAST_OF_THREE, ui, self, [progress(1.0), next, state(1.0)]);
        }
        else
        {
            columns_from(LEAST_OF_TWO, ui, self, [progress(0.42), state(0.58)]);
        }
        // Measured from the top of the page, so that scrolling changes nothing.
        let used = ui.cursor().top() - top;
        let places = self.nearest_to_do(MOST_KINDS);
        self.land_around(ui, ui.clip_rect().height() - used, None, &places);
    }
}

pub(super) fn has_cleanable_pending_run(ui_state: &ManagerWindow) -> bool
{
    return ui_state.pending_runs.iter().any(|record| return record.status != PendingRunStatus::Running);
}

#[derive(Clone, Copy)]
pub(super) enum WorkflowStatus
{
    Ready,
    Review,
    Waiting,
}

pub(super) fn readiness_label(ui_state: &ManagerWindow) -> &'static str
{
    return match run_status(ui_state)
    {
        WorkflowStatus::Ready => "Ready",
        WorkflowStatus::Review => "Needs review",
        WorkflowStatus::Waiting => "Setup incomplete",
    };
}

pub(super) fn run_status(ui_state: &ManagerWindow) -> WorkflowStatus
{
    return if !ui_state.pending_runs.is_empty()
    {
        WorkflowStatus::Review
    }
    else if enabled_profile_count(ui_state) > 0
    {
        WorkflowStatus::Ready
    }
    else
    {
        WorkflowStatus::Waiting
    };
}

pub(super) fn enabled_profile_count(ui_state: &ManagerWindow) -> usize
{
    let entries = selected_profile_entries(&ui_state.state, &ui_state.selected_profile);
    return entries.iter().filter(|entry| return entry.enabled).count();
}
