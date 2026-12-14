//! The dismissible banner that keeps the most recent error on screen.

use eframe::egui;
use super::super::san_andreas_mod_ui::SanAndreasModUi;

pub(super) const ERROR_BANNER_RED: u8 = 200;

pub(super) const ERROR_BANNER_GREEN: u8 = 64;

pub(super) const ERROR_BANNER_BLUE: u8 = 64;

impl SanAndreasModUi
{
    /// A dismissible banner for the most recent error, so it persists instead of
    /// being overwritten by the next transient status line.
    pub(in crate::ui) fn error_banner(&mut self, ctx: &egui::Context)
    {
        let Some(message) = self.last_error.to_owned() else {
            return;
        };
        let color =
            egui::Color32::from_rgb(ERROR_BANNER_RED, ERROR_BANNER_GREEN, ERROR_BANNER_BLUE);
        egui::TopBottomPanel::top("error_banner").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Dismiss").clicked()
                {
                    self.last_error = None;
                }
                ui.colored_label(color, "⚠");
                ui.colored_label(color, message);
            });
        });
    }
}
