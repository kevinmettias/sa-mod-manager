//! The launch choice the Steam prompt shows: play the active profile, open the manager, or play without mods.

use std::sync::{Arc, OnceLock};
use eframe::egui;
use crate::prelude::*;
use super::window_style::{Emphasis, Resizing, action_button, launch_window_options, manager_visuals};

/// What the player chose in the launch window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchChoice
{
    /// Launch the active profile.
    Play,
    /// The same, with the manager's map open beside the game.
    PlayWithMap,
    /// Open the manager window.
    Manager,
    /// Start Steam's own command, with no mods.
    NoMods,
}

impl LaunchChoice
{
    /// The word the shim reads back from the window's output.
    pub fn word(self) -> &'static str
    {
        return match self
        {
            Self::Play => "last-profile",
            Self::PlayWithMap => "last-profile-with-map",
            Self::Manager => "manager",
            Self::NoMods => "no-mods",
        };
    }
}

/// What the launch window shows.
pub struct LaunchChoiceRequest
{
    /// The game's display name (`Saints Row 2`).
    pub game_name: String,
    /// The active profile's display name, when one is selected.
    pub profile: Option<String>,
    /// A native run is still applied to the game folder, so "no mods" would
    /// not start the game unmodded.
    pub is_run_pending: bool,
}

/// Show the launch window and wait for a choice; `None` when it was closed
/// without one.
pub fn run_launch_choice(request: LaunchChoiceRequest) -> Result<Option<LaunchChoice>, AppError>
{
    let chosen: Arc<OnceLock<LaunchChoice>> = Arc::new(OnceLock::new());
    let window_choice = Arc::clone(&chosen);
    let title = format!("SA Mod Manager - {}", request.game_name);
    let height = if request.is_run_pending { PENDING_WINDOW_HEIGHT } else { WINDOW_HEIGHT };
    let size = egui::vec2(WINDOW_WIDTH, height);
    let options = launch_window_options(&title, size, Resizing::Fixed);
    eframe::run_native(
        &title,
        options,
        Box::new(move |_| {
            let window: Box<dyn eframe::App> = Box::new(ChoiceWindow {
                request,
                chosen: window_choice,
            });
            return Ok(window);
        }),
    )
    .map_err(|err| AppError::Tool(format!("could not open the launch window: {err}")))?;
    return Ok(chosen.get().copied());
}

const WINDOW_WIDTH: f32 = 460.0;
const WINDOW_HEIGHT: f32 = 262.0;
const PENDING_WINDOW_HEIGHT: f32 = 317.0;

struct ChoiceWindow
{
    request: LaunchChoiceRequest,
    chosen: Arc<OnceLock<LaunchChoice>>,
}

impl ChoiceWindow
{
    fn draw(&self, ui: &mut egui::Ui, ctx: &egui::Context)
    {
        ui.heading(&self.request.game_name);
        match &self.request.profile
        {
            Some(profile) => ui.label(format!("Active profile: {profile}")),
            None => ui.weak("No active profile is selected. Open the manager to choose one."),
        };
        ui.add_space(SECTION_SPACE);
        let play_label = match &self.request.profile
        {
            Some(profile) => format!("Play with {profile}"),
            None => "Play with the active profile".to_string(),
        };
        let can_play = self.request.profile.is_some();
        if ui
            .add_enabled_ui(can_play, |ui| action_button(ui, &play_label, Emphasis::Primary))
            .inner
            .clicked()
        {
            self.choose(ctx, LaunchChoice::Play);
        }
        if ui
            .add_enabled_ui(can_play, |ui| action_button(ui, "Play, with the map beside the game", Emphasis::Secondary))
            .inner
            .clicked()
        {
            self.choose(ctx, LaunchChoice::PlayWithMap);
        }
        if action_button(ui, "Open the mod manager", Emphasis::Secondary).clicked()
        {
            self.choose(ctx, LaunchChoice::Manager);
        }
        if action_button(ui, "Play without mods", Emphasis::Secondary).clicked()
        {
            self.choose(ctx, LaunchChoice::NoMods);
        }
        if self.request.is_run_pending
        {
            ui.add_space(SECTION_SPACE);
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "A previous native run is still applied to the game folder; \"Play without \
                 mods\" cleans it up first, and does not start the game if it cannot.",
            );
        }
        ui.add_space(SECTION_SPACE);
        let hint = if can_play { "Enter plays  ·  Esc closes" } else { "Esc closes" };
        ui.weak(hint);
    }

    /// Record the choice and close; the first choice made is the one kept.
    fn choose(&self, ctx: &egui::Context, choice: LaunchChoice)
    {
        if self.chosen.set(choice).is_ok()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

const SECTION_SPACE: f32 = 8.0;

impl eframe::App for ChoiceWindow
{
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame)
    {
        ctx.set_visuals(manager_visuals());
        if self.request.profile.is_some() && ctx.input(|input| input.key_pressed(egui::Key::Enter))
        {
            self.choose(ctx, LaunchChoice::Play);
        }
        if ctx.input(|input| input.key_pressed(egui::Key::Escape))
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        egui::CentralPanel::default().show(ctx, |ui| self.draw(ui, ctx));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn each_choice_has_the_word_the_shim_reads()
    {
        assert_eq!(LaunchChoice::Play.word(), "last-profile");
        assert_eq!(LaunchChoice::PlayWithMap.word(), "last-profile-with-map");
        assert_eq!(LaunchChoice::Manager.word(), "manager");
        assert_eq!(LaunchChoice::NoMods.word(), "no-mods");
    }

    #[test]
    fn everything_has_room_in_a_window_that_cannot_be_enlarged()
    {
        const MARGIN: f32 = 8.0;
        for (is_run_pending, height) in [(false, WINDOW_HEIGHT), (true, PENDING_WINDOW_HEIGHT)]
        {
            let request = LaunchChoiceRequest { game_name: "Some Game".to_string(), profile: Some("Night".to_string()), is_run_pending };
            let window = ChoiceWindow { request, chosen: Arc::default() };
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WINDOW_WIDTH, height)));
            let mut bottom = 0.0;
            // The first frame has not measured the text yet.
            let context = egui::Context::default();
            for _ in 0..2
            {
                let _ = context.run(egui::RawInput { screen_rect, ..Default::default() }, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        window.draw(ui, ctx);
                        bottom = ui.min_rect().bottom();
                    });
                });
            }
            assert!(bottom <= height - MARGIN && bottom > height - 40.0, "{bottom} of {height}");
        }
    }
}
