//! The Steps tab of the mod info window: external-tool steps and their provider choices.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{ANALYSIS_NOTES_MAX_HEIGHT, ManualStepTarget};

pub(in crate::ui::views) const MIN_PROVIDERS: usize = 2;

pub(in crate::ui::views) struct StepChoice
{
    pub(in crate::ui::views) provider: Option<String>,
    pub(in crate::ui::views) cleared: bool,
}

impl SanAndreasModUi
{

    /// External-tool steps: files a run never copies, with the tool that
    /// applies them, an alternative-installer choice group, and the readme
    /// line that names them.
    pub(in crate::ui::views) fn mod_details_steps_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(item) = self.state.mods.iter().find(|item| item.config.id == id) else {
            ui.label("Mod not found in the library.");
            return;
        };
        let payloads = &item.config.manual_payloads;
        if payloads.is_empty()
        {
            ui.label("No external-tool steps for this mod.");
            return;
        }
        ui.weak("Files a run never copies; apply each with the tool it names.");
        let mut load_shared = false;
        if ui
            .button("External-tool writes")
            .on_hover_text(
                "Read the OpenIV manifests for this profile and list every game file this mod's steps declare they write",
            )
            .clicked()
        {
            load_shared = true;
        }
        let choice_color = ui.visuals().warn_fg_color;
        let peers = self
            .mod_info
            .as_ref()
            .map(|details| &details.manual_step_peers);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for payload in payloads
                {
                    ui.monospace(&payload.path);
                    ui.label(format!("{} — {}", payload.tool, payload.reason));
                    let peer_key = payload.path.to_ascii_lowercase();
                    if let Some(providers) = peers.and_then(|peers| peers.get(&peer_key))
                    {
                        let others: Vec<&str> = providers
                            .iter()
                            .map(String::as_str)
                            .filter(|provider| *provider != id)
                            .collect();
                        if !others.is_empty()
                        {
                            ui.colored_label(
                                choice_color,
                                format!(
                                    "shared with {} (apply one)",
                                    others.join(", ")
                                ),
                            );
                        }
                    }
                    if let Some(group) = &payload.choice_group
                    {
                        ui.colored_label(choice_color, format!("choice: {group} (apply one)"));
                    }
                    if let Some(evidence) = &payload.readme_evidence
                    {
                        ui.weak(evidence);
                    }
                    ui.separator();
                }
            });
        if load_shared
        {
            self.load_step_targets(id);
        }
        let mut apply_click: Option<(String, String)> = None;
        let mut clear_click: Option<String> = None;
        let mut suggest_click = false;
        let shared = self
            .mod_info
            .as_ref()
            .and_then(|details| details.step_targets.as_ref());
        if let Some(targets) = shared
        {
            ui.separator();
            if targets.is_empty()
            {
                ui.weak("No external-tool step declares a game file to write.");
                return;
            }
            ui.horizontal(|ui| {
                ui.strong(format!(
                    "{} game file(s) written by this mod's external steps",
                    targets.len()
                ));
                suggest_click = ui
                    .small_button("Use load-order defaults")
                    .on_hover_text(
                        "Record the enabled mod latest in load order (what a file copy would keep) for every undecided shared external-tool target in this profile",
                    )
                    .clicked();
            });
            egui::ScrollArea::vertical()
                .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for target in targets
                    {
                        let others: Vec<&str> = target
                            .providers
                            .iter()
                            .map(String::as_str)
                            .filter(|provider| *provider != id)
                            .collect();
                        let decision = target
                            .chosen
                            .as_deref()
                            .map(|chosen| format!(" [apply: {chosen}]"))
                            .unwrap_or_default();
                        let also = if others.is_empty()
                        {
                            String::new()
                        }
                        else
                        {
                            format!(" (also: {})", others.join(", "))
                        };
                        ui.monospace(format!("{}{also}{decision}", target.target));
                        let choice = Self::mod_details_step_choice_row(ui, target);
                        let provider = choice.provider;
                        let cleared = choice.cleared;
                        if provider.is_some()
                        {
                            apply_click =
                                provider.map(|provider| (target.target.clone(), provider));
                        }
                        if cleared
                        {
                            clear_click = Some(target.target.clone());
                        }
                    }
                });
        }
        if let Some((target, provider)) = apply_click
        {
            self.choose_step_provider(&target, &provider, id);
        }
        if let Some(target) = clear_click
        {
            self.clear_step_provider(&target, id);
        }
        if suggest_click
        {
            self.suggest_step_defaults(id);
        }
    }
}

impl SanAndreasModUi
{

    /// Provider buttons for one shared target: "apply <mod>" per provider and a
    /// clear button when a decision is recorded. Returns the provider clicked
    /// and whether the decision was cleared.
    pub(in crate::ui::views) fn mod_details_step_choice_row(
        ui: &mut egui::Ui,
        target: &ManualStepTarget,
    ) -> StepChoice
    {
        // Only a target several mods write can have a choice; a
        // single-provider row is information, not a conflict.
        if target.providers.len() < MIN_PROVIDERS
        {
            return StepChoice { provider: None, cleared: false };
        }
        let mut provider_clicked: Option<String> = None;
        let mut clear_clicked = false;
        ui.horizontal(|ui| {
            for provider in &target.providers
            {
                let chosen = target
                    .chosen
                    .as_deref()
                    .map(|current| current.eq_ignore_ascii_case(provider))
                    .unwrap_or(false);
                let label = if chosen { format!("✓ {provider}") } else { format!("apply {provider}") };
                let clicked = ui.small_button(label).clicked();
                if clicked
                {
                    provider_clicked = Some(provider.clone());
                }
            }
            if target.chosen.is_some()
            {
                let clicked = ui.small_button("clear").clicked();
                if clicked
                {
                    clear_clicked = true;
                }
            }
        });
        return StepChoice { provider: provider_clicked, cleared: clear_clicked };
    }
}
