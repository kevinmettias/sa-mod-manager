//! Running one long operation off the UI thread and applying its result when it finishes.

use eframe::egui;
use super::{log_warn, AppError, PackageReport, UpdateCheckReport, UpdateApplyReport, CowBuildReport, CowVerifyReport, CowLaunchReport, DisplayBackfillReport, DisplayRefreshReport, VortexImportReport};
use super::{ActiveRun, ManagerWindow};

/// A long-running operation executing off the UI thread. The UI polls
/// `receiver` each frame and stays responsive (spinner) until it completes.
pub(crate) struct BackgroundTask
{
    pub(crate) label: String,
    pub(super) receiver: std::sync::mpsc::Receiver<TaskResult>,
}

pub(crate) enum TaskResult
{
    Import(Result<(), AppError>),
    Analyze(Result<Box<PackageReport>, AppError>),
    Play(Result<(ActiveRun, std::process::Child), AppError>),
    UpdateCheck(Result<UpdateCheckReport, AppError>),
    UpdateApply(Result<UpdateApplyReport, AppError>),
    EnvironmentBuilt(Result<CowBuildReport, AppError>),
    EnvironmentVerified(Result<CowVerifyReport, AppError>),
    EnvironmentLaunched(Result<CowLaunchReport, AppError>),
    DisplayRefreshed(Result<DisplayRefreshReport, AppError>),
    NamesRead(Result<DisplayBackfillReport, AppError>),
    VortexImported(Result<VortexImportReport, AppError>),
    /// Where the map was written, and how large it got.
    MapWritten(Result<(std::path::PathBuf, [u32; 2]), AppError>),
}

impl ManagerWindow
{

    /// Start a long-running operation off the UI thread. Only one runs at a time;
    /// the worker wakes the UI via `request_repaint` when it finishes.
    pub(crate) fn spawn_task(
        &mut self,
        ctx: &egui::Context,
        label: &str,
        work: impl FnOnce() -> TaskResult + Send + 'static,
    )
    {
        if self.task.is_some()
        {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = work();
            if sender.send(result).is_err()
            {
                log_warn!("background task finished after its receiver was dropped");
            }
            ctx.request_repaint();
        });
        self.last_error = None;
        self.status = format!("working: {label}…");
        self.task = Some(BackgroundTask {
            label: label.to_string(),
            receiver,
        });
    }
}

impl ManagerWindow
{

    pub(crate) fn poll_task(&mut self)
    {
        let Some(task) = self.task.as_ref() else {
            return;
        };
        match task.receiver.try_recv()
        {
            Ok(result) => {
                self.task = None;
                self.apply_task_result(result);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.task = None;
                self.record_error(AppError::Tool(
                    "background task ended unexpectedly".to_string(),
                ));
            }
        }
    }
}

impl ManagerWindow
{

    pub(super) fn apply_task_result(&mut self, result: TaskResult)
    {
        match result
        {
            TaskResult::Import(result) => self.set_action_result(
                "imported package",
                result.map(|_| "imported package".into()),
            ),
            TaskResult::Analyze(result) => self.apply_analysis(result.map(|report| *report)),
            TaskResult::Play(result) => self.apply_play(result),
            TaskResult::UpdateCheck(result) => self.apply_update_check(result),
            TaskResult::UpdateApply(result) => self.apply_update_apply(result),
            TaskResult::EnvironmentBuilt(result) => self.apply_environment_built(result),
            TaskResult::EnvironmentVerified(result) => {
                self.apply_environment_verified(result)
            }
            TaskResult::EnvironmentLaunched(result) => {
                self.apply_environment_launched(result)
            }
            TaskResult::DisplayRefreshed(result) => match result
            {
                Ok(report) => {
                    if let Err(err) = self.reload_state()
                    {
                        self.record_error(err);
                    }
                    else
                    {
                        self.status = format!(
                            "metadata: {} refreshed, {} skipped, {} error(s)",
                            report.refreshed.len(),
                            report.skipped.len(),
                            report.errors.len()
                        );
                    }
                }
                Err(err) => self.record_error(err),
            },
            TaskResult::NamesRead(result) => match result.and_then(|report| return self.reload_state().map(|()| return report))
            {
                Ok(report) => self.status = format!("names and descriptions of {} mods read again", report.updated),
                // Nobody asked for it, and the old names are still there.
                Err(err) => log_warn!("the names of the mods could not be read again: {err}"),
            },
            TaskResult::MapWritten(result) => match result
            {
                Ok((file, [width, height])) => self.status = format!("saved the map as a picture ({width} x {height}): {}", file.display()),
                Err(err) => self.record_error(err),
            },
            TaskResult::VortexImported(result) => match result
            {
                Ok(report) => {
                    if let Err(err) = self.reload_state()
                    {
                        self.record_error(err);
                    }
                    else
                    {
                        self.status = format!(
                            "Vortex: {} imported, {} skipped, {} failed",
                            report.imported, report.skipped, report.failed
                        );
                    }
                }
                Err(err) => self.record_error(err),
            },
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn is_busy(&self) -> bool
    {
        return self.task.is_some();
    }
}

impl ManagerWindow
{

    pub(crate) fn task_label(&self) -> Option<&str>
    {
        return self.task.as_ref().map(|task| task.label.as_str());
    }
}
