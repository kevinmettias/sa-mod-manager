//! The banner that keeps the most recent error on screen until it is closed.

use eframe::egui::{self, Frame, Margin};
use super::failure_card::failure_strip;
use super::super::theme::Colors;
use super::super::window::ManagerWindow;

impl ManagerWindow
{
    /// The most recent error, so that it stays and is not replaced by the next
    /// line of the status bar.
    pub(crate) fn error_banner(&mut self, ctx: &egui::Context)
    {
        let Some(message) = self.last_error.to_owned() else
        {
            return;
        };
        let frame = Frame::new().fill(Colors::of(&ctx.style().visuals).window).inner_margin(Margin::symmetric(14, 6));
        egui::TopBottomPanel::top("error_banner").frame(frame).show(ctx, |ui| {
            if failure_strip(ui, &message, Some("Close the message"))
            {
                self.last_error = None;
            }
        });
    }
}
