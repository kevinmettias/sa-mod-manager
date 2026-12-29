//! Library update status: check controls, the check schedule, the Nexus API key, update batches and cached results.

use eframe::egui;
use crate::views::switch::switch_line;
use super::super::cards::fold;
use super::super::chips::{badge, choice};
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::Icon;
use super::super::page_parts::{ListLine, fold_card, told, text_field};
use crate::theme::colors;
use super::super::super::window::ManagerWindow;
use super::{explained_whole, nexus_api_key, WIDE_FIELD_WIDTH, HEALTH_LIST_LIMIT, UpdateCheckItem};

/// One week, in minutes.
pub(in crate::views) const MAX_UPDATE_INTERVAL_MINUTES: u64 = 7 * 24 * 60;

impl ManagerWindow
{

    pub(in crate::views) fn health_update_status_panel(&mut self, ui: &mut egui::Ui)
    {
        let newer = self.update.status.as_ref().map(|cache| return cache.values().filter(|item| return item.update_available()).count());
        let state = match newer
        {
            None => "Not looked for yet".to_string(),
            Some(0) => "Every mod that was looked up is up to date".to_string(),
            Some(1) => "1 mod has a newer version".to_string(),
            Some(count) => format!("{count} mods have a newer version"),
        };
        fold_card(Icon::Reload, &hints::health::UPDATES, &state).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .button("Read cache")
                    .explained(&hints::health::READ_CACHE)
                    .clicked()
                {
                    self.refresh_update_status();
                }
                if ui
                    .button("Check now")
                    .explained(&hints::health::CHECK_NOW)
                    .clicked()
                {
                    self.check_updates_now(ui.ctx());
                }
                if ui
                    .button("Detect sources")
                    .explained(&hints::health::DETECT_SOURCES)
                    .clicked()
                {
                    self.request_detect_all_update_sources();
                }
                let has_batch = self
                    .update.last_batch
                    .as_ref()
                    .map(|batch| batch.items.iter().any(|item| item.status.starts_with("applied")))
                    .unwrap_or(false);
                let why_not = if has_batch { "" } else { "The newest update changed no mod, or there was none yet" };
                if ui
                    .add_enabled(has_batch, egui::Button::new("Roll back last batch"))
                    .explained(hints::health::ROLL_BACK_LAST.refused(why_not))
                    .clicked()
                {
                    self.request_rollback_update_batch();
                }
            });
            ui.horizontal(|ui| {
                ui.label(hints::health::CHECK_SCOPE.name).explained(&hints::health::CHECK_SCOPE);
                let previous = self.update.scope.clone();
                for (scope, hint) in [("library", &hints::health::SCOPE_LIBRARY), ("profile", &hints::health::SCOPE_PROFILE)]
                {
                    choice(ui, &mut self.update.scope, scope.to_string(), hint.name, None).explained(hint);
                }
                if self.update.scope != previous
                {
                    self.save_update_check_settings();
                }
            });
            if switch_line(ui, &mut self.update.on_start, hints::health::CHECK_ON_START.name)
                .explained(&hints::health::CHECK_ON_START)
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
                .explained(&hints::health::CHECK_INTERVAL)
                .changed()
            {
                self.save_update_check_settings();
            }
            if switch_line(ui, &mut self.update.stop_on_error, hints::health::STOP_ON_ERROR.name)
                .explained(&hints::health::STOP_ON_ERROR)
                .changed()
            {
                self.save_update_check_settings();
            }
            told(
                ui,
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
                    ).explained(hints::health::KEY_STATE.now("There is no key yet. Save key stores one"));
                }
                "environment" =>
                {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Nexus API key comes from the environment; prefer `update auth set` \
                         so it lives in Windows Credential Manager.",
                    ).explained(hints::health::KEY_STATE.now("The key comes from an environment variable, where other programs can read it too"));
                }
                _ =>
                {
                    ui.weak("Nexus API key: configured in Windows Credential Manager").explained(hints::health::KEY_STATE.now("The key is kept by Windows for your user account"));
                }
            }
            ui.horizontal(|ui| {
                ui.add(
                    text_field(&mut self.nexus_key_input)
                        .password(true)
                        .hint_text("Nexus API key")
                        .desired_width(WIDE_FIELD_WIDTH),
                ).explained(&hints::health::KEY_FIELD);
                let why_not = if self.nexus_key_input.trim().is_empty() { "The field beside it is empty" } else { "" };
                if ui.button("Save key").explained(hints::health::KEY_SAVE.refused(why_not)).clicked()
                {
                    self.save_nexus_key_from_ui();
                }
                if ui.button("Clear key").explained(&hints::health::KEY_CLEAR).clicked()
                {
                    self.request_clear_nexus_key();
                }
            });
            if !self.update.batches.is_empty()
            {
                fold(format!(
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
                            let applied = batch
                                .items
                                .iter()
                                .filter(|item| item.status.starts_with("applied"))
                                .count();
                            explained_whole(ui, hints::health::BATCH.named(&batch.batch_id), |ui| {
                                ui.monospace(batch.batch_id.as_str());
                                ui.label(batch.status.as_str());
                                ui.weak(format!(
                                    "{applied}/{} applied",
                                    batch.items.len()
                                ));
                            });
                            if applied > 0
                                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                                && ui
                                    .small_button("Roll back")
                                    .explained(&hints::health::ROLL_BACK)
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
                }).header_response.explained(&hints::health::BATCHES);
            }
            let Some(cache) = self.update.status.as_ref() else {
                ui.weak("No update check has run yet.").explained(&hints::health::NOT_LOOKED_UP);
                return;
            };
            if cache.is_empty()
            {
                ui.weak("No update cache entries. Run Check now.").explained(&hints::health::NOT_LOOKED_UP);
                return;
            }
            let mut rows: Vec<&UpdateCheckItem> = cache.values().collect();
            rows.sort_by(|left, right| left.mod_id.cmp(&right.mod_id));
            for item in rows
            {
                let is_newer = item.update_available();
                let color = if is_newer { colors(ui).accent } else { colors(ui).muted };
                let current = item.current_version.as_deref().unwrap_or("unknown version");
                let versions = if is_newer { format!("{current}  →  {}", item.latest_version) } else { current.to_string() };
                let evidence = item.evidence.as_deref().map(|evidence| return format!("  ·  {evidence}")).unwrap_or_default();
                let about = format!("{versions}  ·  {}{evidence}", item.source_kind);
                let icon = if is_newer { Icon::Import } else { Icon::Check };
                let line = ListLine { icon, color, title: &item.mod_id, told: &about, is_chosen: false };
                let mut is_on_badge = false;
                let response = line.show(ui, |ui| {
                    let status = item.status.as_str();
                    is_on_badge = badge(ui, status, color).explained(hints::health::UPDATE_STATUS.named(status)).contains_pointer();
                });
                // Of two hints for one place the first would never be seen.
                if !is_on_badge
                {
                    response.explained(hints::health::UPDATE_ROW.named(&item.mod_id).now(&about));
                }
            }
        });
    }
}
