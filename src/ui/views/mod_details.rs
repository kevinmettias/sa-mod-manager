//! The per-mod info window and its tabs.

use eframe::egui;
use super::super::san_andreas_mod_ui::{
    ModDetailsTab, SanAndreasModUi,
};
use super::{log_warn, human_bytes, ContentEntry, profile_winner_map, discover_install_at, protected_target_kind, protected_target_kind_for_context, is_documentation_target, winner_claims, pick_effective_winner, RUNNING_STATUS_RED, RUNNING_STATUS_GREEN, RUNNING_STATUS_BLUE, MODLOADER_GRID_COLUMNS, ProviderDifference, pair_lines_by_key, key_value_of_line, option_tree_lines, ReadmeOrderEntry, CONTENT_GRID_COLUMNS, BTreeSet, WIDE_FIELD_WIDTH, ANALYSIS_NOTES_MAX_HEIGHT, compose_command_line, ManualStepTarget, MOD_COLORS};

mod overview_tab;
mod files_tab;
mod versions_tab;
mod conflicts_tab;
mod roots_tab;
mod screenshots;
mod compose_targets;
mod steps_tab;
mod readme_tab;
mod notes_tab;


pub(super) const MOD_CONFIG_PANEL_WIDTH: f32 = 440.0;

pub(super) const MOD_CONFIG_PANEL_HEIGHT: f32 = 560.0;

pub(super) const LOG_PREVIEW_GRID_MIN_COL_WIDTH: f32 = 60.0;

impl SanAndreasModUi
{

    /// The per-mod info window (MO2's Mod Info dialog): Files / Conflicts / Install
    /// roots / Readme for one mod. Shown as a floating, closable window.
    pub(in crate::ui) fn mod_details_window(&mut self, ctx: &egui::Context)
    {
        let Some((id, mut tab, needs_versions)) = self.mod_info.as_ref().map(|details| {
            (
                details.id.clone(),
                details.tab,
                details.tab == ModDetailsTab::Versions && details.versions.is_none(),
            )
        }) else {
            return;
        };
        if needs_versions
        {
            self.load_mod_versions(&id);
        }
        let page_url = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .and_then(|item| item.config.update_source.as_ref())
            .and_then(|source| source.page_url.clone())
            .filter(|url| url.starts_with("https://") || url.starts_with("http://"));
        let update = self
            .content
            .updates
            .as_ref()
            .and_then(|map| map.get(&id))
            .cloned();
        let update_source = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .and_then(|item| item.config.update_source.clone());
        let source_kind = update_source.as_ref().map(|source| source.kind.id().to_string());
        let source_confirmed = update_source
            .as_ref()
            .map(|source| source.confirmed)
            .unwrap_or(false);
        let compat = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .and_then(|item| item.config.game_compatibility.clone())
            .map(|compatibility| (compatibility.origin, compatibility.confirmed));
        let mut open = true;
        let details_title = self.mod_display(&id).title;
        egui::Window::new(format!("Mod: {details_title}"))
            .id(egui::Id::new("mod_details_window"))
            .open(&mut open)
            .resizable(true)
            .default_size([MOD_CONFIG_PANEL_HEIGHT, MOD_CONFIG_PANEL_WIDTH])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut tab, ModDetailsTab::Overview, "Overview");
                    ui.selectable_value(&mut tab, ModDetailsTab::Files, "Files");
                    ui.selectable_value(&mut tab, ModDetailsTab::Conflicts, "Conflicts");
                    ui.selectable_value(&mut tab, ModDetailsTab::Roots, "Install roots");
                    ui.selectable_value(&mut tab, ModDetailsTab::Versions, "Versions");
                    ui.selectable_value(&mut tab, ModDetailsTab::Steps, "Manual steps");
                    ui.selectable_value(&mut tab, ModDetailsTab::Readme, "Readme");
                    ui.selectable_value(&mut tab, ModDetailsTab::Notes, "Notes");
                });
                ui.horizontal(|ui| {
                    if let Some(url) = page_url.as_ref()
                    {
                        if ui.link("Open page").on_hover_text(url.as_str()).clicked()
                        {
                            ui.ctx()
                                .open_url(egui::OpenUrl::new_tab(url.clone()));
                        }
                        if ui.small_button("Copy link").clicked()
                        {
                            ui.ctx().copy_text(url.clone());
                        }
                    }
                    match &source_kind
                    {
                        None =>
                        {
                            if ui
                                .small_button("Detect source")
                                .on_hover_text(
                                    "Scan this mod's readmes and notes for a Nexus/GitHub link",
                                )
                                .clicked()
                            {
                                self.detect_update_source_now(&id);
                            }
                        }
                        Some(kind) =>
                        {
                            ui.weak(format!(
                                "source: {kind}{}",
                                if source_confirmed { "" } else { " (unconfirmed)" }
                            ));
                            if !source_confirmed
                                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                                && ui
                                    .small_button("Confirm")
                                    .on_hover_text(
                                        "Allow update checks to query this source",
                                    )
                                    .clicked()
                            {
                                self.confirm_source_for_mod(&id);
                            }
                        }
                    }
                    match &compat
                    {
                        None =>
                        {
                            if ui
                                .small_button("Detect compat")
                                .on_hover_text(
                                    "Read the mod's readmes for game-version statements \
                                     (stored unconfirmed, warn-only)",
                                )
                                .clicked()
                            {
                                self.detect_mod_compat(&id);
                            }
                        }
                        Some((origin, confirmed)) =>
                        {
                            ui.weak(format!(
                                "compat: {origin}{}",
                                if *confirmed { "" } else { " (unconfirmed)" }
                            ));
                            if ui
                                .small_button("Clear compat")
                                .on_hover_text("Remove the stored game-version ranges")
                                .clicked()
                            {
                                self.clear_mod_compat(&id);
                            }
                        }
                    }
                    if let Some(badge) = &update
                    {
                        if badge.own
                        {
                            let color = ui.visuals().warn_fg_color;
                            ui.colored_label(
                                color,
                                format!(
                                    "Update available{}",
                                    badge
                                        .latest
                                        .as_ref()
                                        .map(|latest| format!(": {latest}"))
                                        .unwrap_or_default()
                                ),
                            );
                            if ui
                                .button("Update…")
                                .on_hover_text(
                                    "Review this mod's update plan, then download and re-import it",
                                )
                                .clicked()
                            {
                                self.plan_update_mod(&id);
                            }
                        }
                        if !badge.dependencies.is_empty()
                        {
                            ui.weak(format!(
                                "Dependency updates: {}",
                                badge.dependencies.join(", ")
                            ));
                        }
                    }
                });
                ui.separator();
                match tab
                {
                    ModDetailsTab::Overview => self.mod_details_overview_tab(ui, &id),
                    ModDetailsTab::Files => self.mod_details_files_tab(ui),
                    ModDetailsTab::Conflicts => self.mod_details_conflicts_tab(ui, &id),
                    ModDetailsTab::Roots => self.mod_details_roots_tab(ui, &id),
                    ModDetailsTab::Versions => self.mod_details_versions_tab(ui, &id),
                    ModDetailsTab::Steps => self.mod_details_steps_tab(ui, &id),
                    ModDetailsTab::Readme => self.mod_details_readme_tab(ui, &id),
                    ModDetailsTab::Notes => self.mod_details_notes_tab(ui, &id),
                }
            });
        if let Some(info) = self.mod_info.as_mut()
        {
            info.tab = tab;
        }
        if !open
        {
            self.mod_info = None;
        }
    }
}
