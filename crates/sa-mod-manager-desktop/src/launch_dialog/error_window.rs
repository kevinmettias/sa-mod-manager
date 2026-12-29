//! The error report the Steam prompt shows when a launch fails: the full message in a selectable box, a button that copies all of it, and the folder where it was logged.

use std::time::{Duration, Instant};
use eframe::egui::{self, CornerRadius, Rect, Stroke, Vec2, pos2};
use crate::prelude::*;
use crate::theme::{self, colors};
use crate::views::{Icon, Weight, labeled_button};
use crate::views::hint::Explained;
use crate::views::hints::window as hints;
use super::banner::{Banner, EDGE};
use super::window_style::{Resizing, begin_look, launch_window_options, whole_window};

/// What failed, for the error window.
pub struct LaunchErrorReport
{
    /// The game's display name (`Saints Row 2`).
    pub game_name: String,
    /// The folder of the game, for its pictures.
    pub game_root: Option<PathBuf>,
    /// One line on what failed (`The active profile could not be launched`).
    pub title: String,
    /// Everything the failure reported.
    pub message: String,
    /// The folder the failure was logged to, when it is known.
    pub log_folder: Option<PathBuf>,
}

impl LaunchErrorReport
{
    /// The whole report as one block of text, as the Copy button copies it.
    pub fn text(&self) -> String
    {
        let mut text = format!(
            "{}\n\n{}\n\nGame: {}\nTime: {}",
            self.title,
            self.message.trim_end(),
            self.game_name,
            human_datetime(unix_now())
        );
        if let Some(folder) = &self.log_folder
        {
            text.push_str(&format!("\nLogs: {}", folder.display()));
        }
        return text;
    }
}

/// Show the error window and wait for it to be closed.
pub fn run_launch_error(report: LaunchErrorReport) -> Result<(), AppError>
{
    let title = format!("SA Mod Manager - {}", report.game_name);
    let size = egui::vec2(WINDOW_WIDTH, WINDOW_HEIGHT);
    let options = launch_window_options(&title, size, Resizing::Allowed);
    crate::graphics::run_window(&title, &options, move |creation| {
        begin_look(&creation.egui_ctx);
        return Box::new(ErrorWindow {
            banner: Banner::of(report.game_name.clone(), report.game_root.clone()),
            report,
            copied_at: None,
        });
    })
    .map_err(|err| AppError::Tool(format!("could not open the error window: {err}")))?;
    return Ok(());
}

const WINDOW_WIDTH: f32 = 700.0;
const WINDOW_HEIGHT: f32 = 500.0;
const BANNER_HEIGHT: f32 = 118.0;

/// How long "Copied" shows after the Copy button is used.
const COPIED_NOTE: Duration = Duration::from_secs(3);

/// Kept below the message for the buttons and where it was logged.
const FOOTER_HEIGHT: f32 = 70.0;

struct ErrorWindow
{
    banner: Banner,
    report: LaunchErrorReport,
    copied_at: Option<Instant>,
}

impl ErrorWindow
{
    fn draw(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = 0.0;
        self.banner.show(ui, BANNER_HEIGHT);
        let whole = ui.max_rect();
        let room = Rect::from_min_max(pos2(whole.left() + EDGE, ui.cursor().top() + 6.0), pos2(whole.right() - EDGE, whole.bottom() - 16.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(room), |ui| {
            let colors = colors(ui);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (sign, _) = ui.allocate_exact_size(Vec2::splat(theme::TITLE_SIZE + 6.0), egui::Sense::hover());
                Icon::Warning.paint(ui.painter(), sign.center(), theme::TITLE_SIZE, colors.danger);
                ui.add(egui::Label::new(theme::strong(ui, &self.report.title, theme::TITLE_SIZE)).wrap());
            });
            ui.add_space(12.0);
            self.draw_message(ui);
            ui.add_space(12.0);
            self.draw_actions(ui);
        });
    }

    fn draw_message(&self, ui: &mut egui::Ui)
    {
        let colors = colors(ui);
        let frame = egui::Frame::new()
            .fill(colors.sunken)
            .stroke(Stroke::new(1.0_f32, colors.line))
            .corner_radius(CornerRadius::same(theme::CARD_CORNER))
            .inner_margin(egui::Margin::symmetric(14, 12));
        frame.show(ui, |ui| {
            let height = (ui.available_height() - FOOTER_HEIGHT).max(40.0);
            egui::ScrollArea::vertical().max_height(height).auto_shrink([false, false]).show(ui, |ui| {
                // A `&str` buffer is read-only: the text can be selected
                // and copied with the mouse or Ctrl+C, never edited.
                let mut message = self.report.message.as_str();
                let text = egui::TextEdit::multiline(&mut message).font(egui::TextStyle::Monospace).frame(false);
                ui.add(text.desired_width(f32::INFINITY)).explained(&hints::ERROR_MESSAGE);
            });
        });
    }

    fn draw_actions(&mut self, ui: &mut egui::Ui)
    {
        let colors = colors(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let is_copied = self.copied_at.is_some_and(|copied| copied.elapsed() < COPIED_NOTE);
            let (icon, text) = if is_copied { (Icon::Check, "Copied") } else { (Icon::Copy, "Copy all") };
            if labeled_button(ui, icon, text, Weight::Main).explained(&hints::COPY_REPORT).clicked()
            {
                ui.ctx().copy_text(self.report.text());
                self.copied_at = Some(Instant::now());
            }
            if is_copied
            {
                ui.ctx().request_repaint_after(COPIED_NOTE);
            }
            if let Some(folder) = self.report.log_folder.clone()
                && labeled_button(ui, Icon::Folder, "Open the log folder", Weight::Plain).explained(hints::OPEN_LOGS.now(folder.display().to_string())).clicked()
            {
                open_folder(&folder);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if labeled_button(ui, Icon::Close, "Close", Weight::Plain).explained(&hints::ERROR_CLOSE).clicked()
                {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
        if let Some(folder) = &self.report.log_folder
        {
            ui.add_space(9.0);
            let told = egui::RichText::new(format!("Written down in {}", folder.display())).size(theme::SMALL_SIZE).color(colors.faint);
            ui.add(egui::Label::new(told).truncate());
        }
    }
}

impl eframe::App for ErrorWindow
{
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame)
    {
        if ctx.input(|input| input.key_pressed(egui::Key::Escape))
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        whole_window(ctx, |ui| self.draw(ui));
    }
}

/// Open a folder in Explorer; a failure is logged, not shown, since the
/// folder is also named in the window.
fn open_folder(folder: &Path)
{
    if let Err(err) = std::process::Command::new("explorer").arg(folder).spawn()
    {
        log_warn!("could not open {}: {err}", folder.display());
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_copied_report_holds_the_whole_error_and_where_it_was_logged()
    {
        let report = LaunchErrorReport {
            game_name: "Saints Row 2".to_string(),
            game_root: None,
            title: "The active profile could not be launched".to_string(),
            message: "usage error: another managed save session is active\nsecond line\n".to_string(),
            log_folder: Some(PathBuf::from("C:/logs")),
        };
        let text = report.text();
        assert!(text.starts_with("The active profile could not be launched\n\n"), "{text}");
        assert!(text.contains("another managed save session is active\nsecond line\n\nGame: Saints Row 2"), "{text}");
        assert!(text.contains("Logs: C:/logs"), "{text}");
    }
}
