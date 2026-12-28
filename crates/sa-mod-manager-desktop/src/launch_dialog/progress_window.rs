//! The window a Steam launch shows while it builds an environment: what is being copied, and how far it has got.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use eframe::egui::{self, CornerRadius, Rect, pos2, vec2};
use crate::prelude::*;
use crate::theme::{self, colors};
use super::banner::{Banner, EDGE};
use super::profiles_at_hand::name_of_profile;
use super::window_style::{Resizing, begin_look, launch_window_options, whole_window};

/// What the progress window names.
pub struct BuildProgressRequest
{
    /// The game's display name (`GTA IV / EFLC`).
    pub game_name: String,
    /// The folder of the game, for its pictures.
    pub game_root: PathBuf,
    /// The profile whose environment is built.
    pub profile: String,
}

/// Run `work` on a worker thread while a window shows the progress it
/// reports, and return what it returns. A launch from Steam builds an
/// environment with no window of its own: where the volume cannot block-clone
/// that is a copy of the whole game, minutes in which the launch looked dead
/// and was stopped part way. The window closes itself when the work ends; one
/// closed early, or one that cannot open (no GPU device), leaves the work
/// running to its end.
pub fn run_with_build_progress<Outcome, Work>(request: BuildProgressRequest, work: Work) -> Result<Outcome, AppError>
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
    let opened = crate::graphics::run_window(&title, &options, move |creation| {
        begin_look(&creation.egui_ctx);
        return Box::new(ProgressWindow {
            profile: name_of_profile(&request.game_root, &request.profile),
            banner: Banner::of(request.game_name, Some(request.game_root)),
            state: window_state,
        });
    });
    if let Err(err) = opened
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

const WINDOW_WIDTH: f32 = 540.0;
const WINDOW_HEIGHT: f32 = 310.0;
const BANNER_HEIGHT: f32 = 150.0;
const BAR_HEIGHT: f32 = 8.0;

/// How often the window reads the worker's progress.
const REFRESH: Duration = Duration::from_millis(250);

struct ProgressWindow
{
    banner: Banner,
    profile: String,
    state: Arc<Mutex<SharedProgress>>,
}

impl eframe::App for ProgressWindow
{
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame)
    {
        let (latest, is_done) = {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            (state.latest.clone(), state.is_done)
        };
        if is_done
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        whole_window(ctx, |ui| self.draw(ui, latest.as_ref()));
        ctx.request_repaint_after(REFRESH);
    }
}

impl ProgressWindow
{
    fn draw(&mut self, ui: &mut egui::Ui, latest: Option<&CowBuildProgress>)
    {
        ui.spacing_mut().item_spacing.y = 0.0;
        self.banner.show(ui, BANNER_HEIGHT);
        let whole = ui.max_rect();
        let room = Rect::from_min_max(pos2(whole.left() + EDGE, ui.cursor().top() + 4.0), pos2(whole.right() - EDGE, whole.bottom()));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(room), |ui| {
            let colors = colors(ui);
            ui.label(theme::strong(ui, format!("Preparing {}", self.profile), theme::TITLE_SIZE));
            ui.add_space(6.0);
            let about = "The game with this profile's mods is put together beside your own copy, which stays as it is. \
                         On a drive that cannot share files this takes a few minutes. The game starts when it is done.";
            ui.add(egui::Label::new(theme::muted(ui, about)).wrap());
            ui.add_space(16.0);
            let progress = latest.filter(|progress| progress.files_total > 0);
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_HEIGHT), egui::Sense::hover());
            let round = CornerRadius::same(4);
            ui.painter().rect_filled(bar, round, colors.line);
            let share = ui.ctx().animate_value_with_time(ui.id().with("share"), progress.map_or(0.0, share_done), REFRESH.as_secs_f32());
            if share > 0.0
            {
                let done = Rect::from_min_size(bar.min, vec2((bar.width() * share).max(BAR_HEIGHT), BAR_HEIGHT));
                ui.painter().rect_filled(done, round, colors.accent);
            }
            ui.add_space(8.0);
            let told = progress.map_or_else(|| return "Looking at what is there already".to_string(), progress_text);
            ui.label(theme::muted(ui, told).size(theme::SMALL_SIZE));
        });
    }
}

/// The share of the files that are done.
fn share_done(progress: &CowBuildProgress) -> f32
{
    #[expect(clippy::cast_precision_loss, reason = "a share of files for a progress bar; exactness is not needed")]
    let share = progress.files_done.min(progress.files_total) as f32 / progress.files_total.max(1) as f32;
    return share;
}

/// `Copying the game: 1200 of 5737 files`.
fn progress_text(progress: &CowBuildProgress) -> String
{
    let phase = match progress.phase
    {
        crate::model::CowBuildPhase::Base => "Copying the game",
        crate::model::CowBuildPhase::Overlay => "Adding the profile's mods",
        crate::model::CowBuildPhase::Finalizing => "Finishing",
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
        assert_eq!(progress_text(&progress), "Copying the game: 1200 of 5737 files");
    }
}

