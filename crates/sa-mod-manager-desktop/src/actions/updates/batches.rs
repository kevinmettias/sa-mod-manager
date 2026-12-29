//! Planning, applying, rolling back and pruning update batches.

use eframe::egui;
use super::super::super::window::{
    ConfirmAction, PendingConfirm, ManagerWindow,
    TaskResult,
};
use super::{UpdateRollbackReport, UpdateApplyReport, rollback_update_batch, Redeployment, build_update_plan, UpdatePlanRequest, UpdateApplyProgress, apply_update_plan, UpdateApplyRequest, BTreeMap, AppError, prune_update_state, DryRun, human_bytes};

pub(in crate::actions) const PRUNE_RECORD_LIMIT: usize = 50;

impl ManagerWindow
{

    pub(crate) fn request_rollback_update_batch(&mut self)
    {
        let Some(batch) = self.update.last_batch.as_ref() else {
            self.status = "no update batch to roll back".to_string();
            return;
        };
        let batch_id = batch.batch_id.clone();
        self.request_rollback_batch_id(&batch_id);
    }
}

impl ManagerWindow
{

    pub(crate) fn request_rollback_batch_id(&mut self, batch_id: &str)
    {
        let Some(batch) = self
            .update.batches
            .iter()
            .find(|batch| batch.batch_id == batch_id)
            .or_else(|| {
                self.update.last_batch
                    .as_ref()
                    .filter(|batch| batch.batch_id == batch_id)
            })
        else
        {
            self.status = format!("batch {batch_id} is not loaded");
            return;
        };
        let applied: Vec<String> = batch
            .items
            .iter()
            .filter(|item| item.status.starts_with("applied"))
            .map(|item| item.mod_id.clone())
            .collect();
        if applied.is_empty()
        {
            self.status = format!("batch {batch_id} has no applied mods");
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Roll back update batch".to_string(),
            message: format!(
                "Restore {} mod(s) from batch `{batch_id}` to their captured versions? The \
                 active profile's environment is rebuilt when it contains them.",
                applied.len()
            ),
            confirm_label: "Roll back".to_string(),
            action: ConfirmAction::RollbackUpdateBatch(batch_id.to_string()),
        });
    }
}

impl ManagerWindow
{

    /// Show a rolled-back update batch.
    pub(in crate::actions) fn show_update_rollback(&mut self, report: &UpdateRollbackReport)
    {
        self.last_error = None;
        self.status = format!("rolled back update batch {}", report.batch.batch_id);
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.refresh_update_status();

    }
}

impl ManagerWindow
{

    /// Show the applied update batch and its rebuilt environment.
    pub(in crate::actions) fn show_update_applied(&mut self, report: &UpdateApplyReport)
    {
        let applied = report
            .batch
            .items
            .iter()
            .filter(|item| item.status == "applied")
            .count();
        let mut status = format!(
            "update batch {}: {applied}/{} applied",
            report.batch.batch_id,
            report.batch.items.len()
        );
        if let Some(environment) = &report.environment_rebuilt
        {
            status.push_str(&format!("; environment rebuilt: {environment}"));
        }
        self.last_error = report
            .batch
            .items
            .iter()
            .find_map(|item| item.error.clone());
        self.update.last_batch = Some(report.batch.clone());
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.refresh_update_status();
        self.status = status;

    }
}

impl ManagerWindow
{

    pub(crate) fn rollback_update_batch_now(&mut self, batch_id: &str)
    {
        let game_root = self.game_root();
        match rollback_update_batch(&game_root, batch_id, Redeployment::Redeploy)
        {
            Ok(report)=> self.show_update_rollback(&report),
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    /// Build a reviewable, profile-scoped update plan from the last check. The
    /// review modal decides whether to apply it; nothing is downloaded here.
    pub(crate) fn plan_update_all(&mut self)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: None,
        include_dependencies: true,
        profile_only: false,
    })
        {
            Ok(plan) if plan.items.is_empty() =>
            {
                self.update.plan = None;
                self.status =
                    "no updates available for this profile; run Check updates first".to_string();
            }
            Ok(plan) =>
            {
                self.status = format!("update plan: {} mod(s) ready for review", plan.items.len());
                self.update.plan_title = "Update all".to_string();
                self.update.plan = Some(plan);
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    /// Build a reviewable plan for one mod (and its out-of-date dependencies).
    pub(crate) fn plan_update_mod(&mut self, mod_id: &str)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: Some(mod_id),
        include_dependencies: true,
        profile_only: false,
    })
        {
            Ok(plan) if plan.items.is_empty() =>
            {
                self.update.plan = None;
                self.status = format!(
                    "no update is available for {mod_id}; run Check updates first"
                );
            }
            Ok(plan) =>
            {
                self.status = format!("update plan: {} mod(s) ready for review", plan.items.len());
                self.update.plan_title = format!("Update {mod_id}");
                self.update.plan = Some(plan);
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn apply_pending_update_plan(&mut self, ctx: &egui::Context)
    {
        let Some(plan) = self.update.plan.take() else {
            return;
        };
        if self.is_busy()
        {
            self.update.plan = Some(plan);
            return;
        }
        let game_root = self.game_root();
        let plan_id = plan.plan_id.clone();
        // this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
        let progress = std::sync::Arc::new(std::sync::Mutex::new(
            None::<UpdateApplyProgress>,
        ));
        let worker_progress = progress.clone();
        self.update.progress = Some(progress);
        self.spawn_task(ctx, "applying updates", move || {
            let callback = |update: UpdateApplyProgress| {
                if let Ok(mut slot) = worker_progress.lock()
                {
                    *slot = Some(update);
                }
            };
            TaskResult::UpdateApply(apply_update_plan(UpdateApplyRequest {
                game_root: &game_root,
                plan_id: &plan_id,
                archives: &BTreeMap::new(),
                redeploy: true,
                stop_on_error: crate::settings::is_update_stop_on_error(),
                progress: Some(&callback),
            }))
        });
    }
}

impl ManagerWindow
{

    pub(crate) fn apply_update_apply(
        &mut self,
        result: Result<UpdateApplyReport, AppError>,
    )
    {
        self.update.progress = None;
        match result
        {
            Ok(report)=> self.show_update_applied(&report),
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    /// Prune captured versions and old update records into restorable trash.
    pub(crate) fn prune_updates(&mut self, dry_run: bool)
    {
        match prune_update_state(
            &self.game_root(),
            self.update.keep_versions,
            PRUNE_RECORD_LIMIT,
            DryRun::from_dry_run(dry_run),
        )
        {
            Ok(report) =>
            {
                let records = report.removed.plans.saturating_add(report.removed.batches);
                self.status = pruned_in_words([report.removed.versions, records], &human_bytes(report.bytes_freed), dry_run);
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

/// What was removed of the older versions of mods, or would be.
fn pruned_in_words([versions, records]: [usize; 2], size: &str, is_only_looked_at: bool) -> String
{
    if versions == 0 && records == 0
    {
        return "There is nothing older than what you keep".to_string();
    }
    let counted = |count: usize, one: &str, several: &str| return format!("{count} {}", if count == 1 { one } else { several });
    let parts = [(versions, counted(versions, "older version", "older versions")), (records, counted(records, "old record", "old records"))];
    let what = parts.into_iter().filter(|(count, _)| return *count > 0).map(|(_, words)| return words).collect::<Vec<_>>().join(" and ");
    return if is_only_looked_at { format!("{what} would go, {size}") } else { format!("Moved to the trash: {what}, {size}") };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn what_goes_is_counted_in_words()
    {
        assert_eq!(pruned_in_words([5, 1], "1.2 GB", true), "5 older versions and 1 old record would go, 1.2 GB");
        assert_eq!(pruned_in_words([1, 0], "3 MB", false), "Moved to the trash: 1 older version, 3 MB");
        assert_eq!(pruned_in_words([0, 0], "0 B", true), "There is nothing older than what you keep");
    }
}
