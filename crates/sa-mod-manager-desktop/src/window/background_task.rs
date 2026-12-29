//! Running one long operation off the UI thread and applying its result when it finishes.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use eframe::egui;
use super::{log_warn, AppError, UpdateCheckReport, UpdateApplyReport, CowBuildReport, CowVerifyReport, CowLaunchReport, DisplayBackfillReport, DisplayRefreshReport, VortexImportReport};
use super::{ActiveRun, ManagerWindow};

/// A long-running operation executing off the UI thread. The UI polls
/// `receiver` each frame and stays responsive (spinner) until it completes.
pub(crate) struct BackgroundTask
{
    pub(crate) label: String,
    pub(super) receiver: std::sync::mpsc::Receiver<TaskResult>,
    share: TaskShare,
}

/// How much of a task is done, for one that can say so.
#[derive(Clone, Default)]
pub(crate) struct TaskShare
{
    /// Nothing as long as the task has not said anything.
    thousandths: Arc<AtomicU32>,
}

impl TaskShare
{
    /// Say how much is done, 0 to 1.
    pub(crate) fn tell(&self, share: f32)
    {
        // cast: allow a share is between 0 and 1
        self.thousandths.store((share.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
    }

    pub(crate) fn told(&self) -> Option<f32>
    {
        let thousandths = u16::try_from(self.thousandths.load(Ordering::Relaxed)).unwrap_or(u16::MAX);
        return (thousandths > 0).then(|| return f32::from(thousandths) / 1000.0);
    }
}

/// An import that has ended: which package it was, and how it went.
pub(crate) struct ImportEnd
{
    pub(crate) package: std::path::PathBuf,
    pub(crate) result: Result<(), AppError>,
}

pub(crate) enum TaskResult
{
    Import(ImportEnd),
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
        self.spawn_told_task(ctx, label, |_| return work());
    }

    /// The same for work that says how much of it is done.
    pub(crate) fn spawn_told_task(&mut self, ctx: &egui::Context, label: &str, work: impl FnOnce(&TaskShare) -> TaskResult + Send + 'static)
    {
        if self.task.is_some()
        {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        let share = TaskShare::default();
        let told = share.clone();
        std::thread::spawn(move || {
            let result = work(&told);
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
            share,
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
            TaskResult::Import(end) => self.finish_import(end),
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

    /// How much of the task is done, when it says so.
    pub(crate) fn task_share(&self) -> Option<f32>
    {
        return self.task.as_ref()?.share.told();
    }

    pub(crate) fn task_label(&self) -> Option<&str>
    {
        return self.task.as_ref().map(|task| task.label.as_str());
    }
}

#[cfg(test)]
mod tests
{
    use super::TaskShare;

    #[test]
    fn a_task_that_says_nothing_has_no_share_and_what_it_says_is_heard_elsewhere()
    {
        let share = TaskShare::default();
        let heard = share.clone();
        assert_eq!(heard.told(), None);
        share.tell(0.42);
        assert!(heard.told().is_some_and(|told| return (told - 0.42).abs() < 0.001));
        share.tell(1.2);
        assert_eq!(heard.told(), Some(1.0));
    }
}
