//! What the launch windows share with each other and with the manager window: its look, and a small centered window kept above the game.

use eframe::egui;
use crate::preferences::UiPreferences;
use crate::theme::{self, Colors};
use crate::views::hint::say_names_only;
use super::super::window::with_program_icon;

/// Whether the player can resize a launch window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Resizing
{
    /// Sized for its content: the launch choice.
    Fixed,
    /// Can be enlarged to read a long message: the error report.
    Allowed,
}

/// Window options for a launch window: centered, sized for its content and
/// kept above Steam and a closing game, which leave their windows in front of
/// anything opened from a launch.
pub(super) fn launch_window_options(title: &str, size: egui::Vec2, resizing: Resizing) -> eframe::NativeOptions
{
    return eframe::NativeOptions {
        viewport: with_program_icon(egui::ViewportBuilder::default())
            .with_title(title)
            .with_inner_size(size)
            .with_min_inner_size(size)
            .with_resizable(resizing == Resizing::Allowed)
            .with_maximize_button(resizing == Resizing::Allowed)
            .with_active(true)
            .with_always_on_top(),
        centered: true,
        persist_window: false,
        ..Default::default()
    };
}

/// Give a new window the manager's faces, and its light or dark colours from the owner's
/// saved preference.
pub(super) fn begin_look(context: &egui::Context)
{
    theme::install(context);
    let preferences = UiPreferences::load();
    theme::apply(context, preferences.dark_mode);
    say_names_only(context, preferences.short_hints);
}

/// Draw over the whole window, up to its edges.
pub(super) fn whole_window(context: &egui::Context, draw: impl FnOnce(&mut egui::Ui))
{
    let colors = Colors::of(&context.style().visuals);
    egui::CentralPanel::default().frame(egui::Frame::new().fill(colors.window)).show(context, draw);
}
