//! The first card of the Overview and of the Play page: the one thing to do
//! next, with the button that does it.

use eframe::egui::{self, CornerRadius, Margin, Stroke, Vec2, vec2};
use super::super::super::state::UiTab;
use super::super::super::window::ManagerWindow;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::moments::ago;
use super::{enabled_profile_count, has_cleanable_pending_run};
use crate::theme::{self, colors};

const TILE_SIDE: f32 = 52.0;
const TITLE_SIZE: f32 = 23.0;

/// What the button of a step does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StepAct
{
    Open(UiTab),
    CleanRuns,
    Play,
}

struct NextStep
{
    icon: Icon,
    title: String,
    about: String,
    button: (&'static str, StepAct),
    /// Another page that helps here.
    other: Option<(Icon, &'static str, UiTab)>,
}

/// When the game ran last, and how that went.
fn last_run(window: &ManagerWindow) -> String
{
    let run = window.telemetry.recent_events.iter().find(|event| return event.kind == "run");
    return run.map(|run| {
        let how = run.detail.split(" \u{b7} ").next().unwrap_or_default().trim();
        // A run that was not followed to its end says only what was copied.
        let is_known = how.starts_with(char::is_alphabetic);
        let how = if is_known { format!(": {}", how.to_lowercase()) } else { String::new() };
        return format!(" Last run {}{how}.", ago(run.created_unix));
    }).unwrap_or_default();
}

/// The first thing that stands between the user and a played game, or playing.
fn next_step(window: &ManagerWindow) -> NextStep
{
    let profile = window.profile_label(&window.selected_profile);
    if has_cleanable_pending_run(window)
    {
        return NextStep {
            icon: Icon::Warning,
            title: "The last run is not cleaned up".to_string(),
            about: "Files of a finished run are still in the game's folder. Take them out before you start another profile.".to_string(),
            button: ("Clean up", StepAct::CleanRuns),
            other: Some((Icon::Play, "Look at the runs", UiTab::Run)),
        };
    }
    if !window.state.has_game_program
    {
        return NextStep {
            icon: Icon::Game,
            title: "The game was not found in this folder".to_string(),
            about: window.inputs.game_root.trim().to_string(),
            button: ("Look at the game", StepAct::Open(UiTab::Game)),
            other: None,
        };
    }
    if window.state.mods.is_empty()
    {
        return NextStep {
            icon: Icon::Import,
            title: "Import your first mod".to_string(),
            about: "Drop a package on the window, or choose one. You see where its files go before anything is changed.".to_string(),
            button: ("Import a mod", StepAct::Open(UiTab::Import)),
            other: None,
        };
    }
    let on = enabled_profile_count(window);
    if on == 0
    {
        return NextStep {
            icon: Icon::Library,
            title: format!("No mod is on in {profile}"),
            about: "Turn on the mods you want to play with, or add some from the library.".to_string(),
            button: ("Choose mods", StepAct::Open(UiTab::Mods)),
            other: None,
        };
    }
    return NextStep {
        icon: Icon::Play,
        title: format!("{profile} is ready"),
        about: format!("{}{}", if on == 1 { "One mod is on.".to_string() } else { format!("{on} mods are on.") }, last_run(window)),
        button: ("Play", StepAct::Play),
        other: Some((Icon::Sliders, "Launch options", UiTab::Run)),
    };
}

impl ManagerWindow
{
    pub(in crate::views) fn next_step_card(&mut self, ui: &mut egui::Ui)
    {
        let mut step = next_step(self);
        // A page does not lead to itself.
        step.other = step.other.filter(|(_, _, tab)| return *tab != self.tab);
        let colors = colors(ui);
        let frame = egui::Frame::new()
            .fill(theme::mixed(colors.surface, colors.accent, 0.09))
            .stroke(Stroke::new(1.0_f32, theme::mixed(colors.line, colors.accent, 0.35)))
            .corner_radius(CornerRadius::same(theme::CARD_CORNER))
            .inner_margin(Margin::symmetric(20, 18));
        frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(16.0, 4.0);
                let (tile, _) = ui.allocate_exact_size(Vec2::splat(TILE_SIDE), egui::Sense::hover());
                ui.painter().rect_filled(tile, CornerRadius::same(theme::CARD_CORNER), theme::mixed(colors.surface, colors.accent, 0.24));
                step.icon.paint(ui.painter(), tile.center(), TILE_SIDE * 0.5, colors.accent);
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(theme::strong(ui, step.title, TITLE_SIZE)).wrap());
                    ui.add(egui::Label::new(theme::muted(ui, step.about)).wrap());
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (text, act) = step.button;
                        let is_idle = act != StepAct::Play || !self.is_busy();
                        let button = ui.add_enabled_ui(is_idle, |ui| return labeled_button(ui, step.icon, text, Weight::Main)).inner;
                        if button.on_disabled_hover_text("A background task is running").clicked()
                        {
                            self.take_step(ui.ctx(), act);
                        }
                        if let Some((icon, text, tab)) = step.other
                            && labeled_button(ui, icon, text, Weight::Plain).clicked()
                        {
                            self.tab = tab;
                        }
                    });
                });
            });
        });
    }

    fn take_step(&mut self, context: &egui::Context, act: StepAct)
    {
        match act
        {
            StepAct::Open(tab) => self.tab = tab,
            StepAct::CleanRuns => self.cleanup_stale_pending_runs(),
            StepAct::Play =>
            {
                // The card is about the profile, whatever the bar has chosen.
                self.selected_run_target = 0;
                self.run_selected_target(context);
            }
        }
    }
}
