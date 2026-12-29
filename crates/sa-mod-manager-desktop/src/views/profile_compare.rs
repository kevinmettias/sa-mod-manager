//! The two-profile compare panel and its membership, enabled and load-order diff.

use eframe::egui;
use crate::views::page_parts::picker;
use super::cards::fold;
use super::hint::Explained;
use super::hints;
use super::super::window::ManagerWindow;
use super::{render_profile_diff, collect_profile_diff};

pub(super) const COMPARE_COMBO_WIDTH: f32 = 180.0;

pub(super) const COMPARE_REPORT_HEIGHT: f32 = 360.0;

pub(super) const COMPARE_PANEL_MIN_PROFILES: usize = 2;

impl ManagerWindow
{
    /// Pick two profiles and show the same membership/enabled/load-order diff
    /// as `profile-diff`.
    pub(super) fn profile_compare_panel(&mut self, ui: &mut egui::Ui)
    {
        if self.state.profiles.len() < COMPARE_PANEL_MIN_PROFILES
        {
            return;
        }
        let profiles: Vec<(String, String)> = self
            .state
            .profiles
            .iter()
            .map(|name| (name.clone(), self.profile_label(name)))
            .collect();
        if self.profile_panel.compare_left.is_empty()
        {
            self.profile_panel.compare_left = self.selected_profile.clone();
        }
        if self.profile_panel.compare_right.is_empty()
        {
            self.profile_panel.compare_right = profiles
                .iter()
                .map(|(id, _)| id.clone())
                .find(|id| id != &self.profile_panel.compare_left)
                .unwrap_or_default();
        }
        let shown = fold("Compare profiles")
            .id_salt("profile_compare")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let first = picker("profile_diff_left")
                        .width(COMPARE_COMBO_WIDTH)
                        .selected_text(
                            profiles
                                .iter()
                                .find(|(id, _)| id == &self.profile_panel.compare_left)
                                .map(|(_, label)| label.as_str())
                                .unwrap_or("(choose)"),
                        )
                        .show_ui(ui, |ui| {
                            for (id, label) in &profiles
                            {
                                ui.selectable_value(
                                    &mut self.profile_panel.compare_left,
                                    id.clone(),
                                    label,
                                )
                                .explained(hints::profiles::COMPARED_PROFILE.named(label));
                            }
                        });
                    first.response.explained(&hints::profiles::FIRST_PROFILE);
                    ui.label("vs");
                    let second = picker("profile_diff_right")
                        .width(COMPARE_COMBO_WIDTH)
                        .selected_text(
                            profiles
                                .iter()
                                .find(|(id, _)| id == &self.profile_panel.compare_right)
                                .map(|(_, label)| label.as_str())
                                .unwrap_or("(choose)"),
                        )
                        .show_ui(ui, |ui| {
                            for (id, label) in &profiles
                            {
                                ui.selectable_value(
                                    &mut self.profile_panel.compare_right,
                                    id.clone(),
                                    label,
                                )
                                .explained(hints::profiles::COMPARED_PROFILE.named(label));
                            }
                        });
                    second.response.explained(&hints::profiles::SECOND_PROFILE);
                    if ui.button("Compare").explained(&hints::profiles::COMPARE_TWO).clicked()
                    {
                        self.compare_selected_profiles();
                    }
                    if self.profile_panel.compare_report.is_some()
                        // condition-operand: allow: each operand is one yes-or-no question about the panel; a predicate would add a call without naming anything
                        && ui.button("Clear").explained(&hints::profiles::CLEAR_REPORT).clicked()
                    {
                        self.profile_panel.compare_report = None;
                    }
                });
                if let Some(report) = &self.profile_panel.compare_report
                {
                    egui::ScrollArea::both()
                        .id_salt("profile_diff_report")
                        .max_height(COMPARE_REPORT_HEIGHT)
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(render_profile_diff(report)).monospace(),
                            )
                            .explained(&hints::profiles::REPORT);
                        });
                }
            });
        shown.header_response.explained(&hints::profiles::COMPARE_PROFILES);
    }

    /// Recompute the compare panel from the two chosen profiles.
    pub(super) fn compare_selected_profiles(&mut self)
    {
        self.last_error = None;
        let left = self.profile_panel.compare_left.trim().to_string();
        let right = self.profile_panel.compare_right.trim().to_string();
        if left.is_empty() || right.is_empty()
        {
            self.status = "choose two profiles to compare".to_string();
            self.profile_panel.compare_report = None;
            return;
        }
        if left == right
        {
            self.status = "choose two different profiles to compare".to_string();
            self.profile_panel.compare_report = None;
            return;
        }
        match collect_profile_diff(&self.game_root(), &left, &right)
        {
            Ok(report) =>
            {
                self.status = if report.has_differences()
                {
                    format!("compared `{left}` with `{right}`")
                }
                else
                {
                    format!("`{left}` and `{right}` are identical")
                };
                self.profile_panel.compare_report = Some(report);
            }
            Err(error) =>
            {
                self.last_error = Some(error.to_string());
                self.profile_panel.compare_report = None;
            }
        }
    }
}
