//! The window a Steam launch shows while it builds an environment: what is being copied, and how far it has got.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use eframe::egui;
use crate::prelude::*;
use super::window_style::{Resizing, launch_window_options, manager_visuals};

/// What the progress window names.
pub(crate) struct BuildProgressRequest
{
    /// The game's display name (`GTA IV / EFLC`).
    pub(crate) game_name: String,
    /// The profile whose environment is built.
    pub(crate) profile: String,
}

/// Run `work` on a worker thread while a window shows the progress it
/// reports, and return what it returns. A launch from Steam builds an
/// environment with no window of its own: where the volume cannot block-clone
/// that is a copy of the whole game, minutes in which the launch looked dead
/// and was stopped part way. The window closes itself when the work ends; one
/// closed early, or one that cannot open (no GPU device), leaves the work
/// running to its end.
pub(crate) fn run_with_build_progress<Outcome, Work>(request: BuildProgressRequest, work: Work) -> Result<Outcome, AppError>
where
    Outcome: Send + 'static,
    Work: FnOnce(&dyn Fn(CowBuildProgress)) -> Outcome + Send + 'static,
{
    let state = Arc::new(Mutex::new(SharedProgress::default()));
    let worker_state = Arc::clone(&state);
    let worker = std::thread::spawn(move || {
        let report = |update: CowBuildProgress| {
            worker_state.lock().unwrap_or_else(PoisonError::into_inner).latest = Some(update);
        };
        let outcome = work(&report);
        worker_state.lock().unwrap_or_else(PoisonError::into_inner).is_done = true;
        return outcome;
    });
    let title = format!("SA Mod Manager - {}", request.game_name);
    let options = launch_window_options(&title, egui::vec2(WINDOW_WIDTH, WINDOW_HEIGHT), Resizing::Fixed);
    let window_state = Arc::clone(&state);
    if let Err(err) = eframe::run_native(
        &title,
        options,
        Box::new(move |_| {
            let window: Box<dyn eframe::App> = Box::new(ProgressWindow {
                profile: request.profile,
                state: window_state,
            });
            return Ok(window);
        }),
    )
    {
        log_warn!("could not open the build progress window ({err}); building without it");
    }
    return worker
        .join()
        .map_err(|_| AppError::Tool("the environment build stopped unexpectedly".to_string()));
}

/// What the worker has reported so far.
#[derive(Default)]
struct SharedProgress
{
    latest: Option<CowBuildProgress>,
    is_done: bool,
}

const WINDOW_WIDTH: f32 = 520.0;
const WINDOW_HEIGHT: f32 = 170.0;
/// How often the window reads the worker's progress.
const REFRESH: Duration = Duration::from_millis(250);
const SECTION_SPACE: f32 = 8.0;

struct ProgressWindow
{
    profile: String,
    state: Arc<Mutex<SharedProgress>>,
}

impl eframe::App for ProgressWindow
{
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame)
    {
        ctx.set_visuals(manager_visuals());
        let (latest, is_done) = {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            (state.latest.clone(), state.is_done)
        };
        if is_done
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(format!("Preparing `{}`", self.profile));
            ui.add_space(SECTION_SPACE);
            ui.label(
                "Building the profile's environment: a separate copy of the game. Where the drive \
                 cannot clone files this copies the whole game, which can take several minutes. \
                 The game starts when it is done.",
            );
            ui.add_space(SECTION_SPACE);
            ui.add(progress_bar(latest.as_ref()));
        });
        ctx.request_repaint_after(REFRESH);
    }
}

/// The bar for the latest report: the share of files done, and the phase.
fn progress_bar(latest: Option<&CowBuildProgress>) -> egui::ProgressBar
{
    let Some(progress) = latest.filter(|progress| progress.files_total > 0) else {
        return egui::ProgressBar::new(0.0).text("starting").animate(true);
    };
    #[expect(clippy::cast_precision_loss, reason = "a share of files for a progress bar; exactness is not needed")]
    let share = progress.files_done.min(progress.files_total) as f32 / progress.files_total as f32;
    return egui::ProgressBar::new(share).text(progress_text(progress));
}

/// `copying the game: 1200 of 5737 files`.
fn progress_text(progress: &CowBuildProgress) -> String
{
    let phase = match progress.phase
    {
        crate::model::CowBuildPhase::Base => "copying the game",
        crate::model::CowBuildPhase::Overlay => "adding the profile's mods",
        crate::model::CowBuildPhase::Finalizing => "finishing",
    };
    return format!("{phase}: {} of {} files", progress.files_done, progress.files_total);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_progress_names_the_phase_in_words_and_counts_files()
    {
        let progress = CowBuildProgress {
            phase: crate::model::CowBuildPhase::Base,
            files_done: 1200,
            files_total: 5737,
        };
        assert_eq!(progress_text(&progress), "copying the game: 1200 of 5737 files");
    }
}

