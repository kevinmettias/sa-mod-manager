//! The Overview tab: recommended next action, workflow stages, game descriptor and recent signals.

use eframe::egui;
use super::super::san_andreas_mod_ui::{
    PendingRunStatus, SanAndreasModUi,
};
use super::super::state::UiTab;
use super::super::widgets::selected_profile_entries;
use super::{discover_install_at, summary_tile, SummaryTile};

pub(super) const WORKFLOW_GRID_MIN_COL_WIDTH: f32 = 120.0;

impl SanAndreasModUi
{
    pub(in crate::ui) fn home_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Overview");
        ui.label("Your recommended next step and where this profile sits in the workflow.");
        ui.separator();
        // Profile / enabled / cleanup live in the toolbar + status bar now, and
        // the current profile is the always-visible centre list, so Overview is
        // just guidance: next action, workflow stage, and recent signals. Game
        // Setup moved to the left panel so it is visible on every screen.
        self.next_action_panel(ui);
        ui.separator();
        self.workflow_panel(ui);
        ui.separator();
        self.game_descriptor_panel(ui);
        ui.separator();
        self.recent_signal_panel(ui);
    }

    /// Adapter/strategy information for the selected install, rendered from the
    /// same descriptor the CLI uses (no SA-only assumptions on this page).
    pub(super) fn game_descriptor_panel(&mut self, ui: &mut egui::Ui)
    {
        let context = crate::game::GameContext::resolve(&self.game_root());
        let Some(install) = context.install.as_ref() else {
            if let Some(err) = context.ambiguity_error()
            {
                ui.colored_label(ui.visuals().warn_fg_color, err.to_string());
                return;
            }
            if let Some(external) = context.external_install()
            {
                ui.strong("Game");
                ui.label(format!("{} [{}]", external.display_name, external.game));
                ui.weak(external.root.display().to_string());
                for variant in &external.variants
                {
                    ui.label(format!("{} ({})", variant.display_name, variant.id));
                    ui.weak(format!("executables: {}", variant.executables.join(", ")));
                    if !variant.episodes.is_empty()
                    {
                        ui.weak(format!("episodes: {}", variant.episodes.join(", ")));
                    }
                }
                return;
            }
            ui.weak("No supported game install detected at the selected folder.");
            return;
        };
        ui.strong("Game");
        ui.label(format!(
            "{} [{}]",
            install.display_name,
            install.adapter.as_str()
        ));
        ui.weak(&install.root);
        for variant in &install.variants
        {
            ui.label(format!("{} ({})", variant.display_name, variant.id));
            ui.weak(format!(
                "placement {} · launch {} · saves {} · bootstrap {}",
                variant.strategies.placement,
                variant.strategies.launch,
                variant.strategies.saves,
                variant.strategies.bootstrap
            ));
            if !variant.episodes.is_empty()
            {
                ui.weak(format!("episodes: {}", variant.episodes.join(", ")));
            }
        }
    }
}

pub(super) fn recommended_action(ui_state: &SanAndreasModUi) -> RecommendedAction
{
    if has_cleanable_pending_run(ui_state)
    {
        return RecommendedAction {
            detail: "Finished temporary files are still materialized. Clean them before launching another profile.",
            primary_label: "Clean finished runs",
            primary_tab: None,
            secondary: Some(("Review cleanup", UiTab::Run)),
        };
    }
    if !is_game_executable_present(ui_state)
    {
        return RecommendedAction {
            detail: "The game executable was not detected in the configured folder.",
            primary_label: "Review setup",
            primary_tab: Some(UiTab::Home),
            secondary: None,
        };
    }
    if ui_state.state.mods.is_empty()
    {
        return RecommendedAction {
            detail: "Import a package, review its readme hints, then add it to a profile.",
            primary_label: "Import a mod",
            primary_tab: Some(UiTab::Import),
            secondary: None,
        };
    }
    if enabled_profile_count(ui_state) == 0
    {
        return RecommendedAction {
            detail: "The selected profile has no enabled mods yet — tick them in the centre list.",
            primary_label: "Open library",
            primary_tab: Some(UiTab::Mods),
            secondary: None,
        };
    }
    return RecommendedAction {
        detail: "This profile is ready for an ephemeral launch.",
        primary_label: "Play profile",
        primary_tab: Some(UiTab::Run),
        secondary: Some(("View telemetry", UiTab::Telemetry)),
    };
}

impl SanAndreasModUi
{
    pub(super) fn next_action_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.group(|ui| {
            ui.heading("Recommended Next Step");
            let action = recommended_action(self);
            ui.label(action.detail);
            ui.horizontal(|ui| {
                if ui.button(action.primary_label).clicked()
                {
                    match action.primary_tab
                    {
                        Some(tab) => self.tab = tab,
                        None => self.cleanup_stale_pending_runs(),
                    }
                }
                if let Some((label, tab)) = action.secondary
                {
                    if ui.button(label).clicked()
                    {
                        self.tab = tab;
                    }
                }
            });
        });
    }

    pub(super) fn workflow_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Workflow");
        // Game setup lives in the always-visible left panel, so it is not repeated
        // here — the workflow starts from importing mods.
        egui::Grid::new("home_workflow")
            .striped(true)
            .min_col_width(WORKFLOW_GRID_MIN_COL_WIDTH)
            .show(ui, |ui| {
                workflow_row(
                    ui,
                    "1. Import",
                    import_status(self),
                    "Review archive contents and readme-driven install proposals.",
                );
                workflow_row(
                    ui,
                    "2. Profile",
                    profile_status(self),
                    "Enable mods and set load order in the centre list.",
                );
                workflow_row(
                    ui,
                    "3. Play",
                    run_status(self),
                    "Launch temporarily, then clean the game folder back to vanilla.",
                );
            });
    }

    pub(super) fn recent_signal_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Recent Signals");
        let issues = self.telemetry.missing_sources.saturating_add(self.telemetry.blocked_bootstrap);
        ui.horizontal_wrapped(|ui| {
            summary_tile(ui, SummaryTile { label: "Readme proposals", value: &self.readme_proposals.len().to_string() });
            summary_tile(ui, SummaryTile { label: "Pending cleanup", value: &self.pending_runs.len().to_string() });
            summary_tile(ui, SummaryTile { label: "Overwrites tracked", value: &self.telemetry.overwritten_files.to_string() });
            summary_tile(ui, SummaryTile { label: "Issues tracked", value: &issues.to_string() });
        });
        ui.horizontal(|ui| {
            if ui.button("Review telemetry").clicked()
            {
                self.tab = UiTab::Telemetry;
            }
            if ui.button("Check cleanup").clicked()
            {
                self.tab = UiTab::Run;
            }
        });
    }
}

pub(super) struct RecommendedAction
{
    pub(super) detail: &'static str,
    pub(super) primary_label: &'static str,
    pub(super) primary_tab: Option<UiTab>,
    pub(super) secondary: Option<(&'static str, UiTab)>,
}

pub(super) fn has_cleanable_pending_run(ui_state: &SanAndreasModUi) -> bool
{
    return ui_state
        .pending_runs
        .iter()
        .any(|record| record.status != PendingRunStatus::Running);
}

pub(super) fn is_game_executable_present(ui_state: &SanAndreasModUi) -> bool
{
    return ui_state
        .state
        .infrastructure
        .iter()
        .any(|item| item.present && item.is_game_executable);
}

#[derive(Clone, Copy)]
pub(super) enum WorkflowStatus
{
    Ready,
    Review,
    Waiting,
}

impl WorkflowStatus
{
    pub(super) fn label(self) -> &'static str
    {
        return match self
        {
            WorkflowStatus::Ready => "ready",
            WorkflowStatus::Review => "needs review",
            WorkflowStatus::Waiting => "waiting",
        };
    }
}

pub(super) fn workflow_row(ui: &mut egui::Ui, stage: &str, status: WorkflowStatus, detail: &str)
{
    ui.strong(stage);
    ui.label(status.label());
    ui.label(detail);
    ui.end_row();
}

pub(super) fn import_status(ui_state: &SanAndreasModUi) -> WorkflowStatus
{
    return if !ui_state.readme_proposals.is_empty()
    {
        WorkflowStatus::Review
    }
    else if ui_state.state.mods.is_empty()
    {
        WorkflowStatus::Waiting
    }
    else
    {
        WorkflowStatus::Ready
    };
}

pub(super) fn profile_status(ui_state: &SanAndreasModUi) -> WorkflowStatus
{
    return if enabled_profile_count(ui_state) > 0
    {
        WorkflowStatus::Ready
    }
    else if ui_state.state.mods.is_empty()
    {
        WorkflowStatus::Waiting
    }
    else
    {
        WorkflowStatus::Review
    };
}

pub(super) fn readiness_label(ui_state: &SanAndreasModUi) -> &'static str
{
    return match run_status(ui_state)
    {
        WorkflowStatus::Ready => "Ready",
        WorkflowStatus::Review => "Needs review",
        WorkflowStatus::Waiting => "Setup incomplete",
    };
}

pub(super) fn run_status(ui_state: &SanAndreasModUi) -> WorkflowStatus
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

pub(super) fn enabled_profile_count(ui_state: &SanAndreasModUi) -> usize
{
    return selected_profile_entries(&ui_state.state, &ui_state.selected_profile)
        .iter()
        .filter(|entry| entry.enabled)
        .count();
}
