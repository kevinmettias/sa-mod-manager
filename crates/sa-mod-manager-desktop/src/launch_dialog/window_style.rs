//! What the launch windows share with the manager window: its light or dark palette, the wgpu renderer, and a small centered window kept above the game.

use eframe::egui;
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

/// How an action button stands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Emphasis
{
    /// The action the window leads to, filled with the selection color the
    /// manager marks such an action with.
    Primary,
    /// Any other action.
    Secondary,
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
            .with_active(true)
            .with_always_on_top(),
        // The manager window's renderer: OpenGL context creation aborts the
        // process on some Windows driver setups.
        renderer: eframe::Renderer::Wgpu,
        centered: true,
        persist_window: false,
        ..Default::default()
    };
}

/// The palette the manager window uses, from the owner's saved preference.
pub(super) fn manager_visuals() -> egui::Visuals
{
    use super::super::preferences::UiPreferences;
    return if UiPreferences::load().dark_mode
    {
        egui::Visuals::dark()
    }
    else
    {
        egui::Visuals::light()
    };
}

/// A full-width button for one of a window's actions.
pub(super) fn action_button(ui: &mut egui::Ui, label: &str, emphasis: Emphasis) -> egui::Response
{
    let width = ui.available_width();
    return sized_action_button(ui, label, emphasis, width);
}

/// An action button of a fixed width, for a row of them.
pub(super) fn sized_action_button(ui: &mut egui::Ui, label: &str, emphasis: Emphasis, width: f32) -> egui::Response
{
    let text = egui::RichText::new(label).size(ACTION_TEXT_SIZE);
    let mut button = egui::Button::new(text);
    if emphasis == Emphasis::Primary
    {
        button = button.fill(ui.visuals().selection.bg_fill);
    }
    let size = egui::vec2(width, ACTION_HEIGHT);
    return ui.add_sized(size, button);
}

/// The height and text size of a window's action buttons.
const ACTION_HEIGHT: f32 = 36.0;
const ACTION_TEXT_SIZE: f32 = 15.0;
