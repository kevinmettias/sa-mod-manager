//! The copy-on-write environment: deployment mode, building, verifying, launching and deleting it.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    ConfirmAction, PendingConfirm, SanAndreasModUi,
    TaskResult,
};
use super::{CowVerifyReport, environment_status, CowBuildOptions, ForceMode, CowBuildProgress, rebuild_environment_with_options_and_progress, build_environment_with_options_and_progress, CowBuildReport, AppError, human_bytes, verify_environment, DeploymentMode, set_profile_deployment, CowLaunchReport, launch_environment, LaunchWait, delete_environment};

impl SanAndreasModUi
{

    /// Show the environment verification summary.
    pub(in crate::ui::actions) fn show_environment_verified(&mut self, report: &CowVerifyReport)
    {
        let summary = if report.ok
        {
            "verified: every environment file matches the manifest".to_string()
        }
        else
        {
            format!(
                "verify failed: {} missing, {} changed",
                report.missing.len(),
                report.changed.len()
            )
        };
        self.status = summary.clone();
        self.summaries.environment_verify = Some(summary);
        self.last_error = if report.ok
        {
            None
        }
        else
        {
            Some("the environment does not match its manifest; rebuild it".to_string())
        };

    }
}

impl SanAndreasModUi
{

    /// Read the selected profile's copy-on-write environment status. The
    /// manifest can be large, so this is cached and refreshed on tab entry.
    pub(in crate::ui) fn refresh_environment(&mut self)
    {
        let profile = self.selected_profile.clone();
        match environment_status(&self.game_root(), &profile)
        {
            Ok(status) => self.environment = Some((profile, status)),
            Err(err) =>
            {
                self.environment = None;
                self.last_error = Some(err.to_string());
            }
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn build_environment_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let options = CowBuildOptions {
            force: ForceMode::from_force(self.force_preflight),
            ..CowBuildOptions::default()
        };
        // Decide from the environment on disk, not from the cached status for
        // whichever profile was selected when the panel last loaded. A profile
        // switched to after its environment exists must rebuild, not call the
        // "build" path that refuses an existing deployment.
        let built = environment_status(&game_root, &profile)
            .map(|status| status.built)
            .unwrap_or(false);
        let label = if built
        {
            "rebuilding environment"
        }
        else
        {
            "building environment"
        };
        self.summaries.environment_verify = None;
        // this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
        let progress = std::sync::Arc::new(std::sync::Mutex::new(
            None::<CowBuildProgress>,
        ));
        self.environment_progress = Some(progress.clone());
        let worker_progress = progress.clone();
        let repaint = ctx.clone();
        self.spawn_task(ctx, label, move || {
            let callback = |update: CowBuildProgress| {
                if let Ok(mut slot) = worker_progress.lock()
                {
                    *slot = Some(update);
                }
                repaint.request_repaint();
            };
            // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
            let callback_ref: &dyn Fn(CowBuildProgress) = &callback;
            let result = if built
            {
                rebuild_environment_with_options_and_progress(&game_root, &profile, options, Some(callback_ref))
            }
            else
            {
                build_environment_with_options_and_progress(&game_root, &profile, options, Some(callback_ref))
            };
            TaskResult::EnvironmentBuilt(result)
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn apply_environment_built(
        &mut self,
        result: Result<CowBuildReport, AppError>,
    )
    {
        self.environment_progress = None;
        match result
        {
            Ok(report) =>
            {
                self.status = format!(
                    "environment {}: {} base files ({} linked, {} copied), {} overlay files, {}",
                    report.profile,
                    report.stats.base.files,
                    report.stats.base.linked,
                    report.stats.base.copied,
                    report.stats.overlay_files,
                    human_bytes(report.stats.copied_bytes)
                );
                self.last_error = None;
                self.refresh_environment();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn verify_environment_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        self.spawn_task(ctx, "verifying environment", move || {
            let verify_environment_value = verify_environment(&game_root, &profile);
            TaskResult::EnvironmentVerified(verify_environment_value)
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn apply_environment_verified(
        &mut self,
        result: Result<CowVerifyReport, AppError>,
    )
    {
        match result
        {
            Ok(report)=> self.show_environment_verified(&report),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    /// How the selected profile is launched: the journaled native run (the
    /// default) or its isolated copy-on-write environment.
    pub(in crate::ui) fn deployment_mode(&self) -> DeploymentMode
    {
        return self
            .state
            .selected_profile
            .as_ref()
            .map(|profile| crate::workspace::effective_deployment_mode(&self.game_root(), profile))
            .unwrap_or(DeploymentMode::Native);
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn set_deployment_mode(&mut self, mode: DeploymentMode)
    {
        let game_root = self.game_root();
        let profile_name = self.selected_profile.clone();
        match set_profile_deployment(&game_root, &profile_name, mode)
        {
            Ok(()) =>
            {
                self.status = format!(
                    "{profile_name}: deployment mode {}",
                    mode.as_key()
                );
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn apply_environment_launched(
        &mut self,
        result: Result<CowLaunchReport, AppError>,
    )
    {
        match result
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = format!(
                    "launched isolated environment for {} (pid {})",
                    report.profile, report.pid
                );
                self.refresh_environment();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn launch_environment_now(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match launch_environment(&game_root, &profile, LaunchWait::Detach)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status =
                    format!("launched isolated environment (pid {})", report.pid);
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn request_delete_environment(&mut self)
    {
        let profile = self.selected_profile.clone();
        let built = self
            .environment
            .as_ref()
            .map(|(name, status)| name == &profile && status.built)
            .unwrap_or(false);
        if !built
        {
            self.status = "no environment to delete".to_string();
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Delete isolated environment".to_string(),
            message: format!(
                "Move the copy-on-write environment for `{profile}` to the manager trash? \
                 The base install is untouched, and the environment can be rebuilt."
            ),
            confirm_label: "Delete".to_string(),
            action: ConfirmAction::DeleteEnvironment(profile),
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn delete_environment_now(&mut self, profile: &str)
    {
        match delete_environment(&self.game_root(), profile)
        {
            Ok(true) =>
            {
                self.status = format!("environment for {profile} moved to trash");
                self.refresh_environment();
            }
            Ok(false) => self.status = format!("no environment for {profile}"),
            Err(err) => self.record_error(err),
        }
    }
}
