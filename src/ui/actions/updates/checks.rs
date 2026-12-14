//! Checking confirmed update sources, the update badges and status, and the update-check settings and Nexus key.

use crate::ui::san_andreas_mod_ui::UiUpdateBadge;
use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    SanAndreasModUi,
    TaskResult,
};
use super::{UpdateCheckReport, Instant, check_updates_in_profile, check_updates, AppError, read_update_cache, list_update_batches, BTreeMap, required_dependency_ids, update_user_config, set_nexus_api_key, clear_nexus_api_key};

impl SanAndreasModUi
{

    /// Summarize an update check and refresh the badges.
    pub(in crate::ui::actions) fn show_update_check(&mut self, report: &UpdateCheckReport)
    {
        let updates = report
            .items
            .iter()
            .filter(|item| item.status == "update-available")
            .count();
        self.status = format!(
            "update check: {updates} update(s), {} skipped, {} error(s)",
            report.skipped.len(),
            report.errors.len()
        );
        self.last_error = if report.errors.is_empty()
        {
            None
        }
        else
        {
            Some(report.errors.join("; "))
        };
        self.refresh_update_status();
        self.refresh_update_badges();

    }
}

impl SanAndreasModUi
{

    /// Run the configured on-start/interval check. Both default to off, so this
    /// is inert unless the config opts in.
    pub(in crate::ui) fn maybe_auto_check_updates(&mut self, ctx: &egui::Context)
    {
        if !self.update.auto_check_started
        {
            self.update.auto_check_started = true;
            self.update.last_check = Some(Instant::now());
            if crate::settings::is_update_check_on_start()
            {
                self.check_updates_now(ctx);
            }
            return;
        }
        if self.is_busy()
        {
            return;
        }
        let Some(interval) = crate::settings::update_check_interval() else {
            return;
        };
        let due = self
            .update.last_check
            .map(|last| last.elapsed() >= interval)
            .unwrap_or(true);
        if due
        {
            self.update.last_check = Some(Instant::now());
            self.check_updates_now(ctx);
        }
    }
}

impl SanAndreasModUi
{

    /// Check confirmed update sources off the UI thread, honoring the configured
    /// library/profile scope. Badges refresh from the cache when it finishes.
    pub(in crate::ui) fn check_updates_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let profile_scope = crate::settings::update_check_scope() == "profile";
        self.spawn_task(ctx, "checking for updates", move || {
            TaskResult::UpdateCheck(if profile_scope
            {
                check_updates_in_profile(&game_root, &profile)
            }
            else
            {
                check_updates(&game_root)
            })
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn apply_update_check(
        &mut self,
        result: Result<UpdateCheckReport, AppError>,
    )
    {
        match result
        {
            Ok(report)=> self.show_update_check(&report),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn refresh_update_status(&mut self)
    {
        self.update.status = Some(read_update_cache(&self.game_root()));
        self.update.batches = list_update_batches(&self.game_root()).unwrap_or_default();
        self.update.last_batch = self.update.batches.first().cloned();
    }
}

impl SanAndreasModUi
{

    /// Rebuild only the update badges from the last `update check` cache.
    pub(in crate::ui) fn refresh_update_badges(&mut self)
    {
        let entries =
            super::super::super::widgets::selected_profile_entries(&self.state, &self.selected_profile);
        let cache = read_update_cache(&self.game_root());
        let mut badges = BTreeMap::new();
        for entry in entries.iter().filter(|entry| entry.enabled)
        {
            let Some(item) = self
                .state
                .mods
                .iter()
                .find(|item| item.config.id == entry.id)
            else
            {
                continue;
            };
            let own = cache
                .get(&entry.id)
                .filter(|item| item.status == "update-available");
            let dependencies: Vec<String> = required_dependency_ids(&item.config)
                .into_iter()
                .filter(|dependency| {
                    cache
                        .get(dependency)
                        .map(|item| item.status == "update-available")
                        .unwrap_or(false)
                })
                .collect();
            if own.is_some() || !dependencies.is_empty()
            {
                badges.insert(
                    entry.id.clone(),
                    UiUpdateBadge {
                        own: own.is_some(),
                        latest: own.map(|item| item.latest_version.clone()),
                        dependencies,
                    },
                );
            }
        }
        self.content.updates = Some(badges);
    }
}

impl SanAndreasModUi
{

    /// Persist the Health tab's update-check settings to the user config.
    /// Settings resolve once per process, so schedule and scope changes apply on
    /// the next manager start; the status says so.
    pub(in crate::ui) fn save_update_check_settings(&mut self)
    {
        let updates = serde_json::json!({
            "update_check_scope": self.update.scope,
            "update_check_on_start": self.update.on_start,
            "update_check_interval_minutes": self.update.interval_minutes,
            "update_stop_on_error": self.update.stop_on_error,
        });
        match update_user_config(updates)
        {
            Ok(path) =>
            {
                self.last_error = None;
                self.status = format!(
                    "saved update-check settings to {}; restart the manager to apply \
                     schedule and scope",
                    path.display()
                );
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn save_nexus_key_from_ui(&mut self)
    {
        let key = self.nexus_key_input.trim().to_string();
        if key.is_empty()
        {
            self.status = "enter a Nexus API key first".to_string();
            return;
        }
        match set_nexus_api_key(&key)
        {
            Ok(()) =>
            {
                self.nexus_key_input.clear();
                self.last_error = None;
                self.status =
                    "Nexus API key saved to Windows Credential Manager".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn clear_nexus_key_from_ui(&mut self)
    {
        match clear_nexus_api_key()
        {
            Ok(()) =>
            {
                self.last_error = None;
                self.status =
                    "Nexus API key cleared from Windows Credential Manager".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}
