//! The first card of the Overview and of the Play page: the one thing to do
//! next, with the button that does it.

use std::path::Path;
use eframe::egui::{self, CornerRadius, Margin, Stroke, Vec2, vec2};
use super::super::super::state::UiTab;
use super::super::super::window::ManagerWindow;
use super::super::game_facts::GameFacts;
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::completion_tab::TimeLeft;
use super::super::moments::{ago, lasting};
use super::play_figures::{FIGURES_SIZE, PlayFigures};
use super::step_ground::StepGround;
use super::{enabled_profile_count, findings_to_mend, has_cleanable_pending_run};
use crate::prelude::{Finding, Severity, unix_now};
use crate::theme::{self, Colors, colors};

const TILE_SIDE: f32 = 52.0;
const TITLE_SIZE: f32 = 23.0;

/// Above and below what stands on the card.
const EDGE: i8 = 18;
const SIDE: i8 = 20;

/// The least room for the words of the card beside how much was played, and what is
/// between the two.
const LEAST_WORDS: f32 = 400.0;
const BEFORE_FIGURES: f32 = 24.0;

/// The room for the drawn name of the game, which stands before the words.
const NAME_ROOM: Vec2 = vec2(136.0, 92.0);

/// What a button of a step does.
#[derive(Clone, Debug, PartialEq, Eq)]
enum StepAct
{
    Open(UiTab),
    /// Become the small window beside the game.
    BesideGame,
    CleanRuns,
    Play,
    /// Put the loader files of this mod into the game's folder, once asked.
    InstallFrom(String),
}

struct StepButton
{
    icon: Icon,
    /// Its name stands on the button.
    hint: &'static Hint,
    act: StepAct,
}

const PLAY: StepButton = StepButton { icon: Icon::Play, hint: &hints::overview::STEP_PLAY, act: StepAct::Play };

impl StepButton
{
    const fn open(icon: Icon, hint: &'static Hint, tab: UiTab) -> Self
    {
        return Self { icon, hint, act: StepAct::Open(tab) };
    }
}

struct NextStep
{
    icon: Icon,
    title: String,
    about: String,
    /// What the card says of the game, for the pointer on its words.
    hint: &'static Hint,
    /// Something is not as it should be, which the card shows by its colour.
    is_warning: bool,
    button: StepButton,
    /// Something else that helps here.
    other: Option<StepButton>,
}

/// The words as they go on in a sentence.
fn begun_small(words: &str) -> String
{
    let mut letters = words.chars();
    return letters.next().map(|first| return first.to_lowercase().chain(letters).collect()).unwrap_or_default();
}

/// When the game ran last, counted from its end like the save that came of it,
/// and how that went.
fn last_run(window: &ManagerWindow) -> String
{
    let run = window.every_run().pop();
    return run.map(|run| {
        return match run.lasted.filter(|_| return !run.has_failed)
        {
            Some(lasted) => format!(" Last played {}, for {}.", ago(run.created_unix.saturating_add(lasted)), lasting(lasted)),
            None => format!(" Last played {}: {}.", ago(run.created_unix), begun_small(&run.told)),
        };
    }).unwrap_or_default();
}

/// Something that the last health check found and that can keep a mod or the
/// game from working.
fn mending_step(finding: &Finding, profile: &str) -> NextStep
{
    let look = StepButton::open(Icon::Health, &hints::overview::STEP_LOOK, UiTab::Health);
    let about = finding.title.clone();
    if finding.severity == Severity::Error
    {
        return NextStep {
            icon: Icon::Warning,
            title: format!("Something needs a look before you play {profile}"),
            about,
            hint: &hints::overview::IS_BROKEN,
            is_warning: true,
            button: look,
            other: Some(PLAY),
        };
    }
    let install = finding.install_from.clone().map(|mod_id| {
        return StepButton { icon: Icon::Import, hint: &hints::overview::STEP_INSTALL, act: StepAct::InstallFrom(mod_id) };
    });
    return NextStep {
        icon: Icon::Warning,
        title: format!("{profile} can be played, but something is missing"),
        about,
        hint: &hints::overview::LACKS_SOMETHING,
        is_warning: true,
        button: PLAY,
        other: Some(install.unwrap_or(look)),
    };
}

/// What helps while the game is played.
fn playing_step(window: &ManagerWindow, game: &str) -> NextStep
{
    let now = window.game_watch.now();
    let since = now.and_then(|now| return now.started_unix).map(|unix| return format!("Started {}", ago(unix)));
    let with = now.and_then(|now| return now.profile.as_ref()).map(|profile| return format!(" with {}", window.profile_label(profile)));
    let started = since.map(|since| return format!("{since}{}. ", with.unwrap_or_default())).unwrap_or_default();
    return NextStep {
        icon: Icon::Play,
        title: format!("{game} is running"),
        about: format!("{started}The map and the checklist follow it. The small window can stay above the game and shows what is near you."),
        hint: &hints::overview::IS_RUNNING,
        is_warning: false,
        button: StepButton { icon: Icon::SmallWindow, hint: &hints::overview::STEP_SMALL_WINDOW, act: StepAct::BesideGame },
        other: Some(StepButton::open(Icon::Map, &hints::overview::OPEN_MAP, UiTab::Map)),
    };
}

/// The first thing that stands between the user and a played game, or playing.
/// A game plays without mods too, so having none is no obstacle.
fn next_step(window: &ManagerWindow, game: &str) -> NextStep
{
    if window.is_game_running()
    {
        return playing_step(window, game);
    }
    let profile = window.profile_label(&window.selected_profile);
    if has_cleanable_pending_run(window)
    {
        return NextStep {
            icon: Icon::Warning,
            title: "The last run is not cleaned up".to_string(),
            about: "Files of a finished run are still in the game's folder. Take them out before you start another profile.".to_string(),
            hint: &hints::overview::IS_UNCLEAN,
            is_warning: true,
            button: StepButton { icon: Icon::Remove, hint: &hints::overview::STEP_CLEAN, act: StepAct::CleanRuns },
            other: Some(StepButton::open(Icon::Play, &hints::overview::STEP_RUNS, UiTab::Run)),
        };
    }
    if !window.state.has_game_program
    {
        return NextStep {
            icon: Icon::Game,
            title: "The game was not found in this folder".to_string(),
            about: window.inputs.game_root.trim().to_string(),
            hint: &hints::overview::IS_NOT_FOUND,
            is_warning: true,
            button: StepButton::open(Icon::Game, &hints::overview::STEP_CHOOSE_GAME, UiTab::Game),
            other: None,
        };
    }
    let has_mods = !window.state.mods.is_empty();
    if let Some(finding) = findings_to_mend(window).first()
    {
        return mending_step(finding, if has_mods { &profile } else { game });
    }
    let on = enabled_profile_count(window);
    let import = StepButton::open(Icon::Import, &hints::overview::IMPORT_MOD, UiTab::Import);
    let choose = StepButton::open(Icon::Library, &hints::overview::STEP_MODS, UiTab::Mods);
    let options = StepButton::open(Icon::Sliders, &hints::overview::STEP_OPTIONS, UiTab::Run);
    let (name, mods, other) = match on
    {
        _ if !has_mods => (game, "There are no mods yet, so the game starts as it is.".to_string(), import),
        0 => (profile.as_str(), "No mod is on in it, so the game starts as it is.".to_string(), choose),
        1 => (profile.as_str(), "One mod is on.".to_string(), options),
        _ => (profile.as_str(), format!("{on} mods are on."), options),
    };
    return NextStep {
        icon: Icon::Play,
        title: format!("{name} is ready"),
        about: format!("{mods}{}{}", if window.is_first_check_running() { " The game is still being checked." } else { "" }, last_run(window)),
        hint: &hints::overview::IS_READY,
        is_warning: false,
        button: PLAY,
        other: Some(other),
    };
}

impl ManagerWindow
{
    /// What to do next, on a card that is at least so tall.
    pub(in crate::views) fn next_step_card(&mut self, ui: &mut egui::Ui, least: f32)
    {
        let art = self.art.follow(ui.ctx(), Path::new(&self.inputs.game_root));
        let mut step = next_step(self, &GameFacts::of(ui.ctx(), &self.inputs.game_root).name);
        let said = step.hint.named(step.title.clone());
        // A page does not lead to itself.
        step.other = step.other.filter(|button| return button.act != StepAct::Open(self.tab));
        // A dark picture makes the whole card dark, also on a light page, as it would be a
        // smear on a light one. The words then have the colours for that.
        let is_dark = art.as_ref().is_some_and(|art| return art.is_dark);
        let colors = if is_dark { Colors::of_theme(true) } else { colors(ui) };
        let ink = if step.is_warning { colors.warning } else { colors.accent };
        let fill = theme::mixed(colors.surface, ink, 0.09);
        let frame = egui::Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, theme::mixed(colors.line, ink, 0.35)))
            .corner_radius(CornerRadius::same(theme::CARD_CORNER))
            .inner_margin(Margin::symmetric(SIDE, EDGE));
        let is_wide = ui.available_width() - 40.0 >= LEAST_WORDS + BEFORE_FIGURES + FIGURES_SIZE.x;
        let figures = if is_wide { PlayFigures::of(&self.every_run(), unix_now()) } else { None };
        frame.show(ui, |ui| {
            if is_dark
            {
                theme::darken(ui);
            }
            ui.set_min_width(ui.available_width());
            let height = (least - f32::from(EDGE) * 2.0).max(0.0);
            ui.set_min_height(height);
            let whole = ui.max_rect();
            let ground = StepGround::begin(ui, art, self.art.is_loading(), fill);
            // What stands on a card with room to spare stands in its middle.
            let content_height = ui.id().with("content-height");
            // Before anything was laid out the name of the game is taken for the tallest.
            let known = ui.data(|data| return data.get_temp::<f32>(content_height)).unwrap_or(NAME_ROOM.y.min(height));
            ui.add_space(((height - known) / 2.0).max(0.0));
            let content = ui.horizontal(|ui| {
                if figures.is_some()
                {
                    ui.set_max_width(whole.width() - FIGURES_SIZE.x - BEFORE_FIGURES);
                }
                ui.spacing_mut().item_spacing = vec2(16.0, 4.0);
                // A warning is seen by its sign; otherwise the game stands for itself.
                if whole.width() < LEAST_WORDS + NAME_ROOM.x || step.is_warning || !ground.show_name(ui, NAME_ROOM)
                {
                    let (tile, sign) = ui.allocate_exact_size(Vec2::splat(TILE_SIDE), egui::Sense::hover());
                    sign.explained(said.clone());
                    ui.painter().rect_filled(tile, CornerRadius::same(theme::CARD_CORNER), theme::mixed(colors.surface, ink, 0.24));
                    step.icon.paint(ui.painter(), tile.center(), TILE_SIDE * 0.5, ink);
                }
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(theme::strong(ui, step.title, TITLE_SIZE)).wrap()).explained(said.clone());
                    ui.add(egui::Label::new(theme::muted(ui, step.about)).wrap()).explained(said);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let buttons = std::iter::once((step.button, Weight::Main)).chain(step.other.map(|other| return (other, Weight::Plain)));
                        for (button, weight) in buttons
                        {
                            // A running task does not get in the way of looking at something.
                            let is_idle = matches!(button.act, StepAct::Open(_) | StepAct::BesideGame) || !self.is_busy();
                            let response = ui.add_enabled_ui(is_idle, |ui| return labeled_button(ui, button.icon, button.hint.name, weight)).inner;
                            if response.explained(button.hint.refused(if is_idle { "" } else { "A background task is running." })).clicked()
                            {
                                self.take_step(ui.ctx(), button.act);
                            }
                        }
                    });
                });
            }).response.rect;
            if (content.height() - known).abs() > 0.5
            {
                ui.data_mut(|data| data.insert_temp(content_height, content.height()));
                ui.ctx().request_repaint();
            }
            let room = egui::Rect::from_min_max(whole.min, egui::pos2(whole.right(), ui.min_rect().bottom()));
            let figures_from = figures.as_ref().map(|_| return whole.right() - FIGURES_SIZE.x);
            ground.finish(ui, room.expand2(vec2(f32::from(SIDE), f32::from(EDGE))), content.right(), figures_from);
            if let Some(figures) = figures
            {
                let sessions = self.play_sessions();
                let left = self.completion.checklist.as_ref().and_then(|checklist| return TimeLeft::of(&checklist.report, &sessions));
                let area = egui::Rect::from_center_size(egui::pos2(whole.right() - FIGURES_SIZE.x / 2.0, room.center().y), FIGURES_SIZE);
                if figures.show(ui, area, left.as_ref())
                {
                    self.tab = UiTab::Telemetry;
                }
            }
        });
    }

    fn take_step(&mut self, context: &egui::Context, act: StepAct)
    {
        match act
        {
            StepAct::Open(tab) => self.tab = tab,
            StepAct::BesideGame => self.go_beside_game(context),
            StepAct::CleanRuns => self.request_cleanup_finished(),
            StepAct::InstallFrom(mod_id) => self.request_install_loader_files(&mod_id),
            StepAct::Play =>
            {
                // The card is about the profile, whatever the bar has chosen.
                self.selected_run_target = 0;
                self.run_selected_target(context);
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests
{
    use super::*;
    use super::super::{WorkflowStatus, run_status};
    use crate::preferences::UiPreferences;
    use crate::prelude::{FixtureValue, ProfileJson, ProfileModEntry, collect_doctor_report, unix_now};
    use crate::test_support::test_fixture_root;
    use crate::window::{GameNow, GameWatch};

    const GAME: &str = "Some Game";

    fn window(name: &str) -> ManagerWindow
    {
        let root = test_fixture_root(name);
        std::fs::create_dir_all(&root).fixture("create the game folder");
        let mut window = ManagerWindow::new(root, UiPreferences::default());
        window.state.has_game_program = true;
        return window;
    }

    /// The same with one mod in its profile, which is on or not.
    pub(in super::super) fn window_with_mod(name: &str, is_on: bool) -> ManagerWindow
    {
        let mut window = window(name);
        let entry = ProfileModEntry { id: "a_mod".to_string(), enabled: is_on, ..Default::default() };
        window.state.selected_profile = Some(ProfileJson { name: window.selected_profile.clone(), mods: vec![entry], ..Default::default() });
        return window;
    }

    pub(in super::super) fn finding(title: &str, severity: Severity, install_from: Option<&str>) -> Finding
    {
        return Finding {
            id: title.to_string(),
            severity,
            category: String::new(),
            title: title.to_string(),
            detail: String::new(),
            evidence: Vec::new(),
            suppressed: false,
            put_aside: false,
            fact: None,
            suggested_fix: None,
            install_from: install_from.map(str::to_string),
        };
    }

    #[test]
    fn a_game_without_mods_can_be_played()
    {
        let mut window = window("next-step-no-mods");
        let step = next_step(&window, GAME);
        assert_eq!((step.title.as_str(), step.button.act), ("Some Game is ready", StepAct::Play));
        assert_eq!(step.other.map(|other| return other.act), Some(StepAct::Open(UiTab::Import)));
        assert_eq!(run_status(&window), WorkflowStatus::Ready);

        window.state.has_game_program = false;
        assert_ne!(next_step(&window, GAME).button.act, StepAct::Play);
        assert_eq!(run_status(&window), WorkflowStatus::Waiting);
        std::fs::remove_dir_all(window.game_root()).fixture("remove the game folder");
    }

    #[test]
    fn a_running_game_is_not_started_again()
    {
        let mut window = window("next-step-running");
        window.game_watch = GameWatch::found(GameNow { profile: Some("Night".to_string()), started_unix: Some(unix_now()) });
        let step = next_step(&window, GAME);
        assert_eq!((step.title.as_str(), step.button.act), ("Some Game is running", StepAct::BesideGame));
        assert_eq!(step.other.map(|other| return other.act), Some(StepAct::Open(UiTab::Map)));
        assert!(step.about.starts_with("Started ") && step.about.contains(" with Night. "), "{}", step.about);

        window.game_watch = GameWatch::found(GameNow::default());
        assert!(next_step(&window, GAME).about.starts_with("The map and the checklist follow it. "), "nobody knows how it was started");
        std::fs::remove_dir_all(window.game_root()).fixture("remove the game folder");
    }

    #[test]
    fn what_only_mods_need_stands_in_the_way_of_mods_alone()
    {
        for (is_on, status) in [(false, WorkflowStatus::Ready), (true, WorkflowStatus::Review)]
        {
            let mut window = window_with_mod(&format!("next-step-mod-on-{is_on}"), is_on);
            let mut report = collect_doctor_report(&window.game_root()).fixture("the game is checked");
            report.findings = vec![Finding { category: "bootstrap".to_string(), ..finding("no loader", Severity::Error, None) }];
            window.doctor = Some(report);
            assert_eq!(run_status(&window), status);
            assert_eq!(next_step(&window, GAME).is_warning, is_on);
            std::fs::remove_dir_all(window.game_root()).fixture("remove the game folder");
        }
    }

    #[test]
    fn what_keeps_a_mod_from_working_is_told_before_ready()
    {
        let mut window = window("next-step-findings");
        let mut report = collect_doctor_report(&window.game_root()).fixture("the game is checked");
        report.findings = vec![finding("a note", Severity::Info, None), finding("cannot be mended here", Severity::Warning, None)];
        window.doctor = Some(report.clone());
        assert!(!next_step(&window, GAME).is_warning, "a warning that nobody can mend here would stand there for ever");
        assert_eq!(run_status(&window), WorkflowStatus::Ready);

        report.findings.push(finding("a library is missing", Severity::Warning, Some("essentials")));
        window.doctor = Some(report.clone());
        let step = next_step(&window, GAME);
        assert_eq!((step.about.as_str(), step.button.act), ("a library is missing", StepAct::Play));
        assert_eq!(step.other.map(|other| return other.act), Some(StepAct::InstallFrom("essentials".to_string())));
        assert_eq!(run_status(&window), WorkflowStatus::Review);

        report.findings.push(finding("no program to start", Severity::Error, None));
        window.doctor = Some(report);
        let step = next_step(&window, GAME);
        assert_eq!((step.about.as_str(), step.button.act), ("no program to start", StepAct::Open(UiTab::Health)), "an error comes first");
        std::fs::remove_dir_all(window.game_root()).fixture("remove the game folder");
    }
}
