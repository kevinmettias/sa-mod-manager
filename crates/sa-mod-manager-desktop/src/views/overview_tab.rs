//! The Overview: what to do next, how far the save is, and what the mods and
//! the game need.

use eframe::egui::{self, vec2};
use super::super::window::{ManagerWindow, PendingRunStatus};
use super::super::widgets::selected_profile_entries;
use super::cards::CARD_GAP;
use crate::theme;

mod next_step;
mod progress_card;
mod state_cards;

/// From this width on, the save stands beside the rest.
const SIDE_BY_SIDE: f32 = 860.0;

/// The part of a wide page that the save takes.
const PROGRESS_SHARE: f32 = 0.42;

impl ManagerWindow
{
    pub(crate) fn home_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        ui.label(theme::strong(ui, "Overview", theme::TITLE_SIZE));
        self.next_step_card(ui);
        let width = ui.available_width();
        if width < SIDE_BY_SIDE
        {
            self.progress_card(ui);
            self.state_cards(ui);
            return;
        }
        let progress = width * PROGRESS_SHARE;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            let part = |ui: &mut egui::Ui, width: f32, draw: &mut dyn FnMut(&mut egui::Ui)| {
                ui.allocate_ui_with_layout(vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(width);
                    draw(ui);
                });
            };
            part(ui, width - progress - CARD_GAP, &mut |ui| self.state_cards(ui));
            part(ui, progress, &mut |ui| self.progress_card(ui));
        });
    }
}

pub(super) fn has_cleanable_pending_run(ui_state: &ManagerWindow) -> bool
{
    return ui_state.pending_runs.iter().any(|record| return record.status != PendingRunStatus::Running);
}

pub(super) fn is_game_executable_present(ui_state: &ManagerWindow) -> bool
{
    return ui_state.state.infrastructure.iter().any(|item| return item.present && item.is_game_executable);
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
