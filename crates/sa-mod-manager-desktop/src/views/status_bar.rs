//! The bottom status bar: task progress, readiness and the latest status line.

use eframe::egui;
use crate::prelude::RuntimeCapability;
use super::super::window::ManagerWindow;
use super::super::widgets::selected_profile_entries;
use super::super::theme::colors;
use super::icons::Icon;
use super::overview_tab::{WorkflowStatus, run_status};
use super::readiness_label;

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
/// The update progress bar reserves 120 px.
pub(super) const PROGRESS_BAR_WIDTH: f32 = 120.0;

impl ManagerWindow
{
    pub(crate) fn status_bar(&mut self, ui: &mut egui::Ui)
    {
        let busy_label = self.task_label().map(str::to_string);
        ui.horizontal(|ui| {
            if let Some(label) = busy_label
            {
                ui.add(egui::Spinner::new());
                ui.strong(format!("{label}…"));
                if let Some(slot) = &self.update.progress
                    && let Ok(guard) = slot.lock()
                    && let Some(progress) = guard.as_ref()
                {
                    ui.label(&progress.stage);
                    if let Some(total) = progress.total.filter(|total| *total > 0)
                    {
                        let fraction = (progress.received as f32 / total as f32).clamp(0.0, 1.0);
                        ui.add(
                            egui::ProgressBar::new(fraction)
                            .desired_width(PROGRESS_BAR_WIDTH)
                            .show_percentage(),
                        );
                    }
                    if progress.total_items > 0
                    {
                        ui.weak(format!(
                            "{}/{}",
                            progress.completed, progress.total_items
                        ));
                    }
                }
                ui.separator();
            }
            let colors = colors(ui);
            let (spot, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            let spot_color = match run_status(self)
            {
                WorkflowStatus::Ready => colors.done,
                WorkflowStatus::Review => colors.warning,
                WorkflowStatus::Waiting => colors.faint,
            };
            ui.painter().circle_filled(spot.center(), 4.0, spot_color);
            ui.label(readiness_label(self));
            ui.separator();

            // At-a-glance state chips, so the status bar is more than a log line.
            let enabled = selected_profile_entries(&self.state, &self.selected_profile)
                .iter()
                .filter(|entry| entry.enabled)
                .count();
            ui.label(format!("{enabled} enabled"));

            if self.game_child.is_some()
            {
                ui.separator();
                Icon::Play.show(ui, 12.0, colors.done);
                ui.colored_label(colors.done, "Game running");
            }
            if let Some(index) = &self.content.index
            {
                ui.separator();
                let conflicts = index.conflict_count();
                if conflicts > 0
                {
                    let warn = ui.visuals().warn_fg_color;
                    ui.colored_label(warn, format!("{conflicts} conflicts"));
                }
                else
                {
                    ui.weak("0 conflicts");
                }
            }
            let pending = self.pending_runs.len();
            if pending > 0
            {
                ui.separator();
                let warn = ui.visuals().warn_fg_color;
                Icon::Warning.show(ui, 14.0, warn);
                ui.colored_label(warn, format!("{pending} to clean"));
            }
            // Post-scan reality checks: what the loader logged last run and
            // script health. Labels come from the package-declared categories.
            if let Some(log) = &self.loader_log
            {
                if !log.is_clean()
                {
                    ui.separator();
                    let warn = ui.visuals().warn_fg_color;
                    let label = self
                        .content_categories()
                        .for_capability(RuntimeCapability::FolderPriorities)
                        .map(|category| return category.short_label())
                        .unwrap_or_else(|| return "Loader".to_string());
                    ui.colored_label(warn, format!("{label} {} err", log.errors.len()))
                        .on_hover_text("The loader reported errors last run — see its viewer");
                }
            }
            if let Some(diag) = &self.script_diagnostics
            {
                let issues = diag
                    .blacklisted_plugins
                    .len()
                    .saturating_add(diag.fxt_conflicts.len())
                    .saturating_add(diag.script_issues.len());
                if issues > 0
                {
                    ui.separator();
                    let warn = ui.visuals().warn_fg_color;
                    let category = self.content_categories().for_capability(RuntimeCapability::ScriptInventory);
                    let label = category
                        .as_ref()
                        .map(|category| return category.short_label())
                        .unwrap_or_else(|| return "Scripts".to_string());
                    let viewer = category
                        .as_ref()
                        .map(|category| return category.label())
                        .unwrap_or_else(|| return "Scripts".to_string());
                    ui.colored_label(warn, format!("{label} {issues}"))
                        .on_hover_text(format!("{viewer} health issues — see its viewer"));
                }
            }

            // "Ready" stands at the start of the line already.
            if self.status != "ready"
            {
                ui.separator();
                // Last and cut short, so that a long one takes no room from the rest.
                ui.add(egui::Label::new(egui::RichText::new(&self.status).color(colors.muted)).truncate()).on_hover_text(&self.status);
            }
        });
    }
}
