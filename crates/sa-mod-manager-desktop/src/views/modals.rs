//! Modal dialogs: destructive-action confirmation, managed-launch save check, vault choice and update plan review.

use eframe::egui;
use super::cards::fold;
use super::hint::Explained;
use super::hints::window as hints;
use super::super::window::ManagerWindow;
use super::{DETAIL_ROW_GAP, human_bytes, write_update_plan};

pub(super) const CONFIRM_MODAL_MAX_WIDTH: f32 = 360.0;

impl ManagerWindow
{
    /// Modal confirmation for destructive actions. Runs the queued action on
    /// confirm, discards it on cancel.
    pub(crate) fn confirm_modal(&mut self, ctx: &egui::Context)
    {
        let Some(confirm) = self.pending_confirm.as_ref() else {
            return;
        };
        let title = confirm.title.clone();
        let message = confirm.message.clone();
        let confirm_label = confirm.confirm_label.clone();

        let mut confirmed = None;
        // A real modal dims and blocks the background, so destructive-action
        // buttons behind it cannot be clicked while the prompt is open.
        let modal = egui::Modal::new(egui::Id::new("confirm_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading(title);
            ui.label(message);
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                if ui.button(&confirm_label).explained(hints::CONFIRM.named(&confirm_label)).clicked()
                {
                    confirmed = Some(true);
                }
                if ui.button("Cancel").explained(&hints::CANCEL).clicked()
                {
                    confirmed = Some(false);
                }
            });
        });
        // Clicking the dimmed backdrop or pressing Escape cancels the action.
        if modal.should_close()
        {
            confirmed = Some(false);
        }

        match confirmed
        {
            Some(true) => {
                if let Some(confirm) = self.pending_confirm.take()
                {
                    self.run_confirmed_action(confirm.action);
                }
            }
            Some(false) => self.pending_confirm = None,
            None => {}
        }
    }

    /// Confirmation for a managed environment launch when the live saves changed
    /// outside the manager. Accepting preserves them as an external revision.
    pub(crate) fn managed_launch_modal(&mut self, ctx: &egui::Context)
    {
        let Some(request) = self.launch.pending_managed.as_ref() else {
            return;
        };
        let changes = request.external_changes.clone();
        let save_set = request.save_set.clone();
        let mut decided: Option<bool> = None;
        let modal = egui::Modal::new(egui::Id::new("managed_launch_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading("Live saves changed outside the manager");
            ui.label(format!(
                "Save set `{save_set}` last left a different live save state. Continuing \
                 preserves the current live saves as an external revision, then materializes \
                 the set and restores the live state after the game exits."
            ));
            egui::ScrollArea::vertical()
                .max_height(CONFIRM_MODAL_MAX_WIDTH)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for line in &changes
                    {
                        ui.monospace(line);
                    }
                });
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                if ui.button("Preserve and launch").explained(&hints::KEEP_AND_LAUNCH).clicked()
                {
                    decided = Some(true);
                }
                if ui.button("Cancel").explained(&hints::CANCEL).clicked()
                {
                    decided = Some(false);
                }
            });
        });
        if modal.should_close()
        {
            decided = Some(false);
        }
        match decided
        {
            Some(true) =>
            {
                if let Some(mut request) = self.launch.pending_managed.take()
                {
                    request.accept_external = true;
                    self.start_managed_launch(ctx, request);
                }
            }
            Some(false) => self.launch.pending_managed = None,
            None => {}
        }
    }

    /// First-use choice for a profile without a save set: inherit the live
    /// saves once or start an empty vault.
    pub(crate) fn vault_choice_modal(&mut self, ctx: &egui::Context)
    {
        let Some(choice) = self.pending_vault_choice.as_ref() else {
            return;
        };
        let save_set = choice.save_set.clone();
        let profile = choice.profile.clone();
        let mut decision: Option<bool> = None;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("vault_choice_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading("First managed launch");
            ui.label(format!(
                "Profile `{profile}` has no save set. Create `{save_set}` as its default \
                 vault now?"
            ));
            ui.label(
                "Inheriting the live saves keeps your current progress. Starting empty begins \
                 a new progression; an existing snapshot can still be selected by binding \
                 another set in Health → Save sets and sessions.",
            );
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                if ui.button("Inherit live saves").explained(&hints::INHERIT_SAVES).clicked()
                {
                    decision = Some(true);
                }
                if ui.button("Start empty").explained(&hints::START_EMPTY).clicked()
                {
                    decision = Some(false);
                }
                if ui.button("Cancel").explained(&hints::CANCEL).clicked()
                {
                    cancel = true;
                }
            });
        });
        if modal.should_close()
        {
            cancel = true;
        }
        if cancel
        {
            self.pending_vault_choice = None;
        }
        else if let Some(inherit) = decision
        {
            self.resolve_vault_choice(
                ctx,
                if inherit
                {
                    crate::actions::VaultStart::InheritLive
                }
                else
                {
                    crate::actions::VaultStart::Empty
                },
            );
        }
    }

    /// Review modal for updates: every planned mod can be included or left out
    /// before any download or import happens. The chosen flags are written back
    /// to the plan file because applying re-reads it.
    pub(crate) fn update_plan_modal(&mut self, ctx: &egui::Context)
    {
        let Some(mut plan) = self.update.plan.take() else {
            return;
        };
        let skipped = plan.skipped.clone();
        let title = if self.update.plan_title.trim().is_empty()
        {
            "Update".to_string()
        }
        else
        {
            self.update.plan_title.clone()
        };
        let count = plan.items.iter().filter(|item| item.include).count();
        let mut decided: Option<bool> = None;
        let modal = egui::Modal::new(egui::Id::new("update_plan_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading(title);
            ui.label(format!(
                "{count} update(s) selected. Each is downloaded and re-imported under its \
                 existing id; the current version and the profile are captured first, so \
                 the batch can be rolled back."
            ));
            ui.add_space(DETAIL_ROW_GAP);
            egui::ScrollArea::vertical()
                .max_height(CONFIRM_MODAL_MAX_WIDTH)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for item in plan.items.iter_mut()
                    {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut item.include, "").explained(hints::INCLUDE_UPDATE.now(item.mod_id.as_str()));
                            ui.monospace(item.mod_id.as_str());
                            match &item.from_version
                            {
                                Some(from) => {
                                    ui.label(format!("{from} → {}", item.to_version));
                                }
                                None => {
                                    ui.label(format!("→ {}", item.to_version));
                                }
                            }
                            if item.is_dependency
                            {
                                ui.weak("dependency");
                            }
                            if let Some(size) = item.download.size
                            {
                                ui.weak(human_bytes(size));
                            }
                            if let Some(compatibility) = &item.compatibility
                            {
                                ui.weak(compatibility.as_str());
                            }
                            ui.weak(format!("[{}]", item.source_kind));
                            if let Some(url) = item.page_url.clone()
                            {
                                if ui
                                    .small_button("page")
                                    .explained(hints::UPDATE_PAGE.now(url.as_str()))
                                    .clicked()
                                {
                                    ui.ctx()
                                        .open_url(egui::OpenUrl::new_tab(url));
                                }
                            }
                        });
                    }
                });
            if !skipped.is_empty()
            {
                fold(format!("Skipped ({})", skipped.len()))
                    .id_salt("update_plan_skipped")
                    .default_open(false)
                    .show(ui, |ui| {
                        for line in &skipped
                        {
                            ui.weak(line);
                        }
                    })
                    .header_response
                    .explained(&hints::SKIPPED_UPDATES);
            }
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                let any = plan.items.iter().any(|item| item.include);
                if ui
                    .add_enabled(any, egui::Button::new("Apply updates"))
                    .explained(hints::APPLY_UPDATES.refused(if any { "" } else { "No update is chosen above" }))
                    .clicked()
                {
                    decided = Some(true);
                }
                if ui.button("Cancel").explained(&hints::CANCEL).clicked()
                {
                    decided = Some(false);
                }
            });
        });
        if modal.should_close()
        {
            decided = Some(false);
        }
        match decided
        {
            Some(true) =>
            {
                match write_update_plan(&self.game_root(), &plan)
                {
                    Ok(_) =>
                    {
                        self.update.plan = Some(plan);
                        self.apply_pending_update_plan(ctx);
                    }
                    Err(err) =>
                    {
                        self.update.plan = Some(plan);
                        self.record_error(err);
                    }
                }
            }
            Some(false) => {}
            None =>
            {
                self.update.plan = Some(plan);
            }
        }
    }
}
