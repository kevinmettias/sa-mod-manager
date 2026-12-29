//! The two-profile compare card and its membership, enabled and load-order diff.

use eframe::egui::{self, vec2};
use crate::views::page_parts::picker;
use super::hint::Explained;
use super::hints;
use super::icons::{Icon, Weight, labeled_button};
use super::page_parts::fold_card;
use super::super::window::ManagerWindow;
use super::{render_profile_diff, collect_profile_diff};
use crate::theme;

pub(super) const COMPARE_REPORT_HEIGHT: f32 = 360.0;

pub(super) const COMPARE_PANEL_MIN_PROFILES: usize = 2;

/// Choose one of `profiles`, which are told by their id and their name.
fn profile_picker(ui: &mut egui::Ui, key: &str, chosen: &mut String, profiles: &[(String, String)]) -> egui::Response
{
    let name = profiles.iter().find(|(id, _)| return id == chosen).map_or("Choose one", |(_, name)| return name.as_str()).to_string();
    let width = ui.available_width();
    let shown = picker(key).width(width).truncate().selected_text(name).show_ui(ui, |ui| {
        for (id, name) in profiles
        {
            ui.selectable_value(chosen, id.clone(), name).explained(hints::profiles::COMPARED_PROFILE.named(name));
        }
    });
    return shown.response;
}

impl ManagerWindow
{
    /// Pick two profiles and show the same membership/enabled/load-order diff
    /// as `profile-diff`.
    pub(super) fn profile_compare_card(&mut self, ui: &mut egui::Ui)
    {
        if self.state.profiles.len() < COMPARE_PANEL_MIN_PROFILES
        {
            return;
        }
        let profiles: Vec<(String, String)> = self.state.profiles.iter().map(|name| return (name.clone(), self.profile_label(name))).collect();
        let panel = &mut self.profile_panel;
        if panel.compare_left.is_empty()
        {
            panel.compare_left = self.selected_profile.clone();
        }
        if panel.compare_right.is_empty()
        {
            let other = profiles.iter().find(|(id, _)| return *id != panel.compare_left);
            panel.compare_right = other.map(|(id, _)| return id.clone()).unwrap_or_default();
        }
        fold_card(Icon::Copy, &hints::profiles::COMPARE_PROFILES, "What one has and the other lacks").show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let panel = &mut self.profile_panel;
            profile_picker(ui, "profile_diff_left", &mut panel.compare_left, &profiles).explained(&hints::profiles::FIRST_PROFILE);
            profile_picker(ui, "profile_diff_right", &mut panel.compare_right, &profiles).explained(&hints::profiles::SECOND_PROFILE);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                let is_two = self.profile_panel.compare_left != self.profile_panel.compare_right;
                let compare = ui.add_enabled_ui(is_two, |ui| return labeled_button(ui, Icon::Copy, hints::profiles::COMPARE_TWO.name, Weight::Plain)).inner;
                if compare.explained(hints::profiles::COMPARE_TWO.refused(if is_two { "" } else { "Choose two different profiles." })).clicked()
                {
                    self.compare_selected_profiles();
                }
                let has_report = self.profile_panel.compare_report.is_some();
                if has_report && labeled_button(ui, Icon::Close, hints::profiles::CLEAR_REPORT.name, Weight::Plain).explained(&hints::profiles::CLEAR_REPORT).clicked()
                {
                    self.profile_panel.compare_report = None;
                }
            });
            if let Some(report) = &self.profile_panel.compare_report
            {
                egui::ScrollArea::both().id_salt("profile_diff_report").max_height(COMPARE_REPORT_HEIGHT).show(ui, |ui| {
                    let report = egui::RichText::new(render_profile_diff(report)).monospace().size(theme::SMALL_SIZE);
                    ui.label(report).explained(&hints::profiles::REPORT);
                });
            }
        });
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
