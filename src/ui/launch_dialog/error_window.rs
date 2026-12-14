//! The error report the Steam prompt shows when a launch fails: the full message in a selectable box, a button that copies all of it, and the folder where it was logged.

use std::time::{Duration, Instant};
use eframe::egui;
use crate::prelude::*;
use super::window_style::{Emphasis, Resizing, launch_window_options, manager_visuals, sized_action_button};

/// What failed, for the error window.
pub(crate) struct LaunchErrorReport
{
    /// The game's display name (`Saints Row 2`).
    pub(crate) game_name: String,
    /// One line on what failed (`The active profile could not be launched`).
    pub(crate) title: String,
    /// Everything the failure reported.
    pub(crate) message: String,
    /// The folder the failure was logged to, when it is known.
    pub(crate) log_folder: Option<PathBuf>,
}

impl LaunchErrorReport
{
    /// The whole report as one block of text, as the Copy button copies it.
    pub(crate) fn text(&self) -> String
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
pub(crate) fn run_launch_error(report: LaunchErrorReport) -> Result<(), AppError>
{
    let title = format!("SA Mod Manager - {}", report.game_name);
    let size = egui::vec2(WINDOW_WIDTH, WINDOW_HEIGHT);
    let options = launch_window_options(&title, size, Resizing::Allowed);
    eframe::run_native(
        &title,
        options,
        Box::new(move |_| {
            let window: Box<dyn eframe::App> = Box::new(ErrorWindow {
                report,
                copied_at: None,
            });
            return Ok(window);
        }),
    )
    .map_err(|err| AppError::Tool(format!("could not open the error window: {err}")))?;
    return Ok(());
}

const WINDOW_WIDTH: f32 = 640.0;
const WINDOW_HEIGHT: f32 = 380.0;
/// How long "Copied" shows after the Copy button is used.
const COPIED_NOTE: Duration = Duration::from_secs(3);
const BUTTON_WIDTH: f32 = 150.0;
const MESSAGE_ROWS: usize = 12;

struct ErrorWindow
{
    report: LaunchErrorReport,
    copied_at: Option<Instant>,
}

impl ErrorWindow
{
    fn draw_message(&self, ui: &mut egui::Ui)
    {
        let footer = ui.spacing().interact_size.y * FOOTER_LINES;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height((ui.available_height() - footer).max(0.0))
                .show(ui, |ui| {
                    // A `&str` buffer is read-only: the text can be selected
                    // and copied with the mouse or Ctrl+C, never edited.
                    let mut message = self.report.message.as_str();
                    ui.add(
                        egui::TextEdit::multiline(&mut message)
                            .font(egui::TextStyle::Monospace)
                            .frame(false)
                            .desired_width(f32::INFINITY)
                            .desired_rows(MESSAGE_ROWS),
                    );
                });
        });
    }

    fn draw_actions(&mut self, ui: &mut egui::Ui, ctx: &egui::Context)
    {
        if let Some(folder) = &self.report.log_folder
        {
            ui.weak(format!("Logged to {}", folder.display()));
        }
        ui.horizontal(|ui| {
            if sized_action_button(ui, "Copy all", Emphasis::Primary, BUTTON_WIDTH).clicked()
            {
                ctx.copy_text(self.report.text());
                self.copied_at = Some(Instant::now());
            }
            if let Some(folder) = self.report.log_folder.clone()
                && sized_action_button(ui, "Open log folder", Emphasis::Secondary, BUTTON_WIDTH).clicked()
            {
                open_folder(&folder);
            }
            if self.copied_at.is_some_and(|copied| copied.elapsed() < COPIED_NOTE)
            {
                ui.label("Copied to the clipboard");
                ctx.request_repaint_after(COPIED_NOTE);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if sized_action_button(ui, "Close", Emphasis::Secondary, BUTTON_WIDTH).clicked()
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

/// Lines kept below the message for the log line and the buttons.
const FOOTER_LINES: f32 = 3.5;

impl eframe::App for ErrorWindow
{
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame)
    {
        ctx.set_visuals(manager_visuals());
        if ctx.input(|input| input.key_pressed(egui::Key::Escape))
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(egui::RichText::new(&self.report.title).color(ui.visuals().error_fg_color));
            ui.add_space(SECTION_SPACE);
            self.draw_message(ui);
            ui.add_space(SECTION_SPACE);
            self.draw_actions(ui, ctx);
        });
    }
}

const SECTION_SPACE: f32 = 6.0;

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
