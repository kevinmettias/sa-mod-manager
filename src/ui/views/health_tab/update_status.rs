//! Library update status: check controls, the check schedule, the Nexus API key, update batches and cached results.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{nexus_api_key, WIDE_FIELD_WIDTH, HEALTH_LIST_LIMIT, UpdateCheckItem};

/// One week, in minutes.
pub(in crate::ui::views) const MAX_UPDATE_INTERVAL_MINUTES: u64 = 7 * 24 * 60;

impl SanAndreasModUi
{

    pub(in crate::ui::views) fn health_update_status_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.collapsing("Update status (library)", |ui| {
            ui.horizontal(|ui| {
                if ui
                    .button("Read cache")
                    .on_hover_text("Reload the last `update check` results")
                    .clicked()
                {
                    self.refresh_update_status();
                }
                if ui
                    .button("Check now")
                    .on_hover_text("Query every confirmed update source")
                    .clicked()
                {
                    self.check_updates_now(ui.ctx());
                }
                if ui
                    .button("Detect sources")
                    .on_hover_text(
                        "Scan readmes and notes for Nexus/GitHub links; stored unconfirmed",
                    )
                    .clicked()
                {
                    self.request_detect_all_update_sources();
                }
                let has_batch = self
                    .update.last_batch
                    .as_ref()
                    .map(|batch| batch.items.iter().any(|item| item.status.starts_with("applied")))
                    .unwrap_or(false);
                if ui
                    .add_enabled(has_batch, egui::Button::new("Roll back last batch"))
                    .on_hover_text(
                        "Restore every mod applied by the newest update batch",
                    )
                    .clicked()
                {
                    self.request_rollback_update_batch();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Check scope");
                let previous = self.update.scope.clone();
                egui::ComboBox::from_id_salt("update_scope")
                    .selected_text(
                        if self.update.scope == "profile"
                        {
                            "Active profile"
                        }
                        else
                        {
                            "Whole imported library"
                        },
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.update.scope,
                            "library".to_string(),
                            "Whole imported library",
                        );
                        ui.selectable_value(
                            &mut self.update.scope,
                            "profile".to_string(),
                            "Active profile",
                        );
                    });
                if self.update.scope != previous
                {
                    self.save_update_check_settings();
                }
            });
            if ui
                .checkbox(
                    &mut self.update.on_start,
                    "Check when the manager starts",
                )
                .changed()
            {
                self.save_update_check_settings();
            }
            if ui
                .add(
                    egui::DragValue::new(&mut self.update.interval_minutes)
                        .range(0..=MAX_UPDATE_INTERVAL_MINUTES)
                        .suffix(" min between automatic checks"),
                )
                .changed()
            {
                self.save_update_check_settings();
            }
            if ui
                .checkbox(
                    &mut self.update.stop_on_error,
                    "Update all stops at the first failure",
                )
                .changed()
            {
                self.save_update_check_settings();
            }
            ui.weak(
                "Saved to the user config; schedule and scope changes apply on the next \
                 manager start.",
            );
            let nexus_source = nexus_api_key().source;
            match nexus_source
            {
                "none" =>
                {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Nexus API key not configured; `update auth set` enables Nexus checks.",
                    );
                }
                "environment" =>
                {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Nexus API key comes from the environment; prefer `update auth set` \
                         so it lives in Windows Credential Manager.",
                    );
                }
                _ =>
                {
                    ui.weak("Nexus API key: configured in Windows Credential Manager");
                }
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.nexus_key_input)
                        .password(true)
                        .hint_text("Nexus API key")
                        .desired_width(WIDE_FIELD_WIDTH),
                );
                if ui.button("Save key").clicked()
                {
                    self.save_nexus_key_from_ui();
                }
                if ui.button("Clear key").clicked()
                {
                    self.clear_nexus_key_from_ui();
                }
            });
            if !self.update.batches.is_empty()
            {
                egui::CollapsingHeader::new(format!(
                    "Recent batches ({})",
                    self.update.batches.len()
                ))
                .id_salt("update_batches")
                .default_open(false)
                .show(ui, |ui| {
                    let mut rollback: Option<String> = None;
                    for batch in self.update.batches.iter().take(HEALTH_LIST_LIMIT)
                    {
                        ui.horizontal(|ui| {
                            ui.monospace(batch.batch_id.as_str());
                            ui.label(batch.status.as_str());
                            let applied = batch
                                .items
                                .iter()
                                .filter(|item| item.status.starts_with("applied"))
                                .count();
                            ui.weak(format!(
                                "{applied}/{} applied",
                                batch.items.len()
                            ));
                            if applied > 0
                                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                                && ui
                                    .small_button("Roll back")
                                    .on_hover_text(
                                        "Restore this batch's applied mods to their captured versions",
                                    )
                                    .clicked()
                            {
                                rollback = Some(batch.batch_id.clone());
                            }
                        });
                    }
                    if let Some(batch_id) = rollback
                    {
                        self.request_rollback_batch_id(&batch_id);
                    }
                });
            }
            let Some(cache) = self.update.status.as_ref() else {
                ui.weak("No update check has run yet.");
                return;
            };
            if cache.is_empty()
            {
                ui.weak("No update cache entries. Run Check now.");
                return;
            }
            let mut rows: Vec<&UpdateCheckItem> = cache.values().collect();
            rows.sort_by(|left, right| left.mod_id.cmp(&right.mod_id));
            let warn = ui.visuals().warn_fg_color;
            for item in rows
            {
                ui.horizontal(|ui| {
                    ui.monospace(item.mod_id.as_str());
                    let color = if item.status == "update-available"
                    {
                        warn
                    }
                    else
                    {
                        ui.visuals().text_color()
                    };
                    ui.colored_label(color, item.status.as_str());
                    let current = item.current_version.as_deref().unwrap_or("(unknown)");
                    ui.label(format!("{current} → {}", item.latest_version));
                    ui.weak(format!("[{}]", item.source_kind));
                });
                if let Some(evidence) = item.evidence.as_deref()
                {
                    ui.weak(evidence);
                }
            }
        });
    }
}
