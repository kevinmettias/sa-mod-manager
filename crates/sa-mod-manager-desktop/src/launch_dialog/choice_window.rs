//! The launch choice the Steam prompt shows: play a profile, open the manager, or play without mods.

use std::sync::{Arc, OnceLock};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Key, Rect, Stroke, Vec2, pos2, vec2};
use crate::prelude::*;
use crate::theme::{self, Colors, colors};
use crate::views::Icon;
use crate::views::hint::{Explained, Hint};
use crate::views::hints::window as hints;
use crate::window::PanelLoad;
use super::banner::{Banner, EDGE};
use super::profiles_at_hand::{ProfileAtHand, ProfilesAtHand, mods_told};
use super::window_style::{Resizing, begin_look, launch_window_options, whole_window};

/// What the player chose in the launch window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchChoice
{
    /// Launch the active profile.
    Play,
    /// The same, with the manager's map open beside the game.
    PlayWithMap,
    /// The same, with only the phone map running on this PC.
    PlayWithPhone,
    /// Open the manager window.
    Manager,
    /// Start Steam's own command, with no mods.
    NoMods,
    /// The same, with the manager's map open beside the game.
    NoModsWithMap,
    /// The same, with only the phone map running on this PC.
    NoModsWithPhone,
}

/// The choices, from above.
const CHOICES: [LaunchChoice; 7] = [
    LaunchChoice::Play,
    LaunchChoice::PlayWithMap,
    LaunchChoice::PlayWithPhone,
    LaunchChoice::Manager,
    LaunchChoice::NoMods,
    LaunchChoice::NoModsWithMap,
    LaunchChoice::NoModsWithPhone,
];

impl LaunchChoice
{
    /// The word the shim reads back from the window's output.
    pub fn word(self) -> &'static str
    {
        return match self
        {
            Self::Play => "last-profile",
            Self::PlayWithMap => "last-profile-with-map",
            Self::PlayWithPhone => "last-profile-with-phone",
            Self::Manager => "manager",
            Self::NoMods => "no-mods",
            Self::NoModsWithMap => "no-mods-with-map",
            Self::NoModsWithPhone => "no-mods-with-phone",
        };
    }

    fn icon(self) -> Icon
    {
        return match self
        {
            Self::Play => Icon::Play,
            Self::PlayWithMap | Self::NoModsWithMap => Icon::Map,
            Self::PlayWithPhone | Self::NoModsWithPhone => Icon::Phone,
            Self::Manager => Icon::Content,
            Self::NoMods => Icon::Game,
        };
    }

    const fn needs_profile(self) -> bool
    {
        return matches!(self, Self::Play | Self::PlayWithMap | Self::PlayWithPhone);
    }

    /// What it does, what it is good for, and when it is the right one.
    fn hint(self) -> &'static Hint
    {
        return match self
        {
            Self::Play => &hints::CHOICE_PLAY,
            Self::PlayWithMap => &hints::CHOICE_MAP,
            Self::PlayWithPhone => &hints::CHOICE_MAP_PHONE,
            Self::Manager => &hints::CHOICE_MANAGER,
            Self::NoMods => &hints::CHOICE_NO_MODS,
            Self::NoModsWithMap => &hints::CHOICE_NO_MODS_MAP,
            Self::NoModsWithPhone => &hints::CHOICE_NO_MODS_PHONE,
        };
    }

    /// What it is called, and what comes of it.
    fn words(self, is_run_pending: bool) -> [&'static str; 2]
    {
        return match self
        {
            Self::Play => ["Play", ""],
            Self::PlayWithMap => ["Play with the map beside the game", "Where you are, and what is left around you"],
            Self::PlayWithPhone => ["Play with the map on your phone", "The game alone on the PC; the phone follows your save"],
            Self::Manager => ["Open the mod manager", "Look at mods, profiles, saves or the map first"],
            Self::NoMods if is_run_pending => ["Play without mods", "Mods of an earlier run are taken out of the game's folder first"],
            Self::NoMods => ["Play without mods", "The game as Steam installed it"],
            Self::NoModsWithMap => ["Play without mods, with the map", "The game as Steam installed it, and the map beside it"],
            Self::NoModsWithPhone => ["Play without mods, map on your phone", "The game alone on the PC; the phone follows your save"],
        };
    }
}

/// What the launch window shows.
pub struct LaunchChoiceRequest
{
    /// The game's display name (`Saints Row 2`).
    pub game_name: String,
    /// The folder of the game, for its pictures and its other profiles.
    pub game_root: Option<PathBuf>,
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
    let options = launch_window_options(&title, egui::vec2(WINDOW_WIDTH, WINDOW_HEIGHT), Resizing::Fixed);
    crate::graphics::run_window(&title, &options, move |creation| {
        begin_look(&creation.egui_ctx);
        return Box::new(ChoiceWindow::new(request, window_choice));
    })
    .map_err(|err| AppError::Tool(format!("could not open the launch window: {err}")))?;
    return Ok(chosen.get().copied());
}

const WINDOW_WIDTH: f32 = 540.0;
const WINDOW_HEIGHT: f32 = 662.0;
const BANNER_HEIGHT: f32 = 174.0;

const MAIN_HEIGHT: f32 = 50.0;
const ROW_HEIGHT: f32 = 52.0;
const PICKER_HEIGHT: f32 = 44.0;
const ICON_SIDE: f32 = 19.0;

/// One profile in the menu, and how many are seen at once.
const LINE_HEIGHT: f32 = 31.0;
const LINES_SEEN: f32 = 8.0;

/// The mouse was moved when it is farther than this from where it lay.
const LEAST_MOVE: f32 = 4.0;

struct ChoiceWindow
{
    request: LaunchChoiceRequest,
    chosen: Arc<OnceLock<LaunchChoice>>,
    banner: Banner,
    load: PanelLoad<ProfilesAtHand>,
    profiles: ProfilesAtHand,
    /// The profile to play, by its place in the list. The active one unless another was picked.
    picked: Option<usize>,
    /// The choice that Enter makes.
    marked: LaunchChoice,
    /// Where the mouse lay when the window opened below it. Until it is moved it marks
    /// nothing: Enter would do something else than is expected.
    mouse_lay: Option<egui::Pos2>,
    is_mouse_moved: bool,
    problem: Option<String>,
}

impl ChoiceWindow
{
    fn new(request: LaunchChoiceRequest, chosen: Arc<OnceLock<LaunchChoice>>) -> Self
    {
        let marked = if request.profile.is_some() { LaunchChoice::Play } else { LaunchChoice::Manager };
        return Self {
            banner: Banner::of(request.game_name.clone(), request.game_root.clone()),
            request,
            chosen,
            load: PanelLoad::default(),
            profiles: ProfilesAtHand::default(),
            picked: None,
            marked,
            mouse_lay: None,
            is_mouse_moved: false,
            problem: None,
        };
    }

    fn follow_mouse(&mut self, context: &egui::Context)
    {
        let Some(place) = context.input(|input| return input.pointer.latest_pos()) else
        {
            return;
        };
        let lay = *self.mouse_lay.get_or_insert(place);
        self.is_mouse_moved = self.is_mouse_moved || lay.distance(place) > LEAST_MOVE;
    }

    fn follow_profiles(&mut self, context: &egui::Context)
    {
        if let Some(Ok(profiles)) = self.load.take_finished()
        {
            // Where none is active the player has to say which it shall be.
            self.picked = profiles.active.filter(|_| return self.request.profile.is_some());
            self.profiles = profiles;
        }
        if let Some(root) = self.request.game_root.clone()
        {
            self.load.start_if_behind(context, 1, move || return Ok(ProfilesAtHand::read(&root)));
        }
    }

    fn can_choose(&self, choice: LaunchChoice) -> bool
    {
        return !choice.needs_profile() || self.request.profile.is_some() || self.picked.is_some();
    }

    /// The name of the profile that Play starts.
    fn profile_name(&self) -> Option<&str>
    {
        let picked = self.picked.and_then(|picked| return self.profiles.all.get(picked));
        return picked.map(|profile| return profile.name.as_str()).or(self.request.profile.as_deref());
    }

    /// Move the mark to the next choice that can be made, or the one before.
    fn move_mark(&mut self, is_down: bool)
    {
        let able: Vec<LaunchChoice> = CHOICES.into_iter().filter(|choice| return self.can_choose(*choice)).collect();
        let after = |choices: &mut dyn Iterator<Item = LaunchChoice>| return choices.skip_while(|choice| return *choice != self.marked).nth(1);
        let next = if is_down { after(&mut able.iter().copied()) } else { after(&mut able.iter().rev().copied()) };
        self.marked = next.unwrap_or(self.marked);
    }

    fn draw(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = 0.0;
        self.banner.show(ui, BANNER_HEIGHT);
        let inner = egui::Margin { left: 0, right: 0, top: 4, bottom: 0 };
        egui::Frame::new().inner_margin(inner).show(ui, |ui| {
            let room = Rect::from_min_max(pos2(ui.max_rect().left() + EDGE, ui.cursor().top()), pos2(ui.max_rect().right() - EDGE, ui.max_rect().bottom()));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(room), |ui| {
                self.profile_picker(ui);
                ui.add_space(12.0);
                for choice in CHOICES
                {
                    let is_able = self.can_choose(choice);
                    let is_made = ui.add_enabled_ui(is_able, |ui| return self.choice_row(ui, choice)).inner;
                    if is_made
                    {
                        self.choose(ui.ctx(), choice);
                    }
                    ui.add_space(if choice == LaunchChoice::Play { 10.0 } else { 2.0 });
                }
                self.last_line(ui);
            });
        });
    }

    /// The profile that is played, which is a menu where there are others.
    fn profile_picker(&mut self, ui: &mut egui::Ui)
    {
        let colors = colors(ui);
        let has_others = (0..self.profiles.all.len()).any(|place| return self.picked != Some(place));
        let sense = if has_others { egui::Sense::click() } else { egui::Sense::hover() };
        let (cell, response) = ui.allocate_exact_size(vec2(ui.available_width(), PICKER_HEIGHT), sense);
        let name = self.profile_name().unwrap_or("No profile is active").to_string();
        let painter = ui.painter();
        let title = painter.text(cell.left_top(), Align2::LEFT_TOP, &name, theme::strong_font(ui.style(), theme::TITLE_SIZE), colors.text);
        let picked = self.picked.and_then(|picked| return self.profiles.all.get(picked));
        let told: Vec<String> = picked.map(|profile| return mods_told(profile.mods_on)).into_iter().chain(self.profiles.last_played.clone()).collect();
        let is_none = self.profile_name().is_none();
        let told = if is_none { if has_others { "Choose the one to play" } else { "Make one in the manager" }.to_string() } else { told.join("  \u{b7}  ") };
        painter.text(cell.left_bottom(), Align2::LEFT_BOTTOM, told, FontId::proportional(theme::SMALL_SIZE), colors.muted);
        if !has_others
        {
            return;
        }
        let ink = if response.hovered() { colors.text } else { colors.muted };
        Icon::ChevronDown.paint(painter, pos2(title.right() + 16.0, title.center().y + 1.0), 16.0, ink);
        let menu = ui.make_persistent_id("profiles");
        if response.clicked()
        {
            ui.memory_mut(|memory| memory.toggle_popup(menu));
        }
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, format!("Profile: {name}")));
        let response = response.explained(hints::PLAY_ANOTHER.now(&name));
        egui::popup_below_widget(ui, menu, &response, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            // The menu is as wide as the row it belongs to, with its own edge.
            let width = cell.width() - ui.spacing().menu_margin.sum().x - 2.0;
            egui::ScrollArea::vertical().max_height(LINE_HEIGHT * LINES_SEEN).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (place, profile) in self.profiles.all.iter().enumerate()
                {
                    if profile_line(ui, width, profile, self.picked == Some(place))
                    {
                        self.picked = Some(place);
                        self.marked = LaunchChoice::Play;
                    }
                }
            });
        });
    }

    /// One choice across the window. Returns whether it was made.
    fn choice_row(&mut self, ui: &mut egui::Ui, choice: LaunchChoice) -> bool
    {
        let colors = colors(ui);
        let is_main = choice == LaunchChoice::Play;
        let height = if is_main { MAIN_HEIGHT } else { ROW_HEIGHT };
        let (cell, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::click());
        let [name, about] = choice.words(self.request.is_run_pending);
        let name = match self.profile_name().filter(|_| return is_main)
        {
            Some(profile) => format!("Play with {profile}"),
            None => name.to_string(),
        };
        let is_able = ui.is_enabled();
        let response = response.explained(choice.hint().named(&name).refused(if is_able { "" } else { "No profile is chosen above" }));
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, is_able, &name));
        let is_moved_over = response.hovered() && self.is_mouse_moved && ui.input(|input| return input.pointer.delta() != Vec2::ZERO);
        if is_able && (is_moved_over || response.gained_focus())
        {
            self.marked = choice;
        }
        let is_marked = is_able && self.marked == choice;
        let look = RowLook::of(colors, is_main, is_marked);
        let painter = ui.painter();
        painter.rect(cell, CornerRadius::same(theme::CARD_CORNER), look.fill, look.edge, egui::StrokeKind::Inside);
        let icon_at = pos2(cell.left() + 26.0, cell.center().y);
        choice.icon().paint(painter, icon_at, ICON_SIDE, look.icon);
        let left = icon_at.x + 24.0;
        if about.is_empty()
        {
            painter.text(pos2(left, cell.center().y), Align2::LEFT_CENTER, name, theme::strong_font(ui.style(), theme::SUBTITLE_SIZE), look.text);
        }
        else
        {
            painter.text(pos2(left, cell.center().y - 1.0), Align2::LEFT_BOTTOM, name, theme::strong_font(ui.style(), theme::BODY_SIZE), look.text);
            painter.text(pos2(left, cell.center().y + 2.0), Align2::LEFT_TOP, about, FontId::proportional(theme::SMALL_SIZE), colors.muted);
        }
        if is_marked
        {
            paint_key(ui, pos2(cell.right() - 14.0, cell.center().y), "Enter", look.text);
        }
        return response.clicked();
    }

    fn last_line(&self, ui: &mut egui::Ui)
    {
        ui.add_space(9.0);
        let colors = colors(ui);
        let (text, ink) = match &self.problem
        {
            Some(problem) => (problem.as_str(), colors.danger),
            None => ("Esc closes this window, and the game does not start", colors.faint),
        };
        ui.add(egui::Label::new(egui::RichText::new(text).size(theme::SMALL_SIZE).color(ink)).truncate());
    }

    /// Record the choice and close; the first choice made is the one kept. Another
    /// profile than the active one becomes active before it is played.
    fn choose(&mut self, context: &egui::Context, choice: LaunchChoice)
    {
        let is_other = self.request.profile.is_none() || self.picked != self.profiles.active;
        let picked = self.picked.filter(|_| return choice.needs_profile() && is_other);
        let picked = picked.and_then(|picked| return self.profiles.all.get(picked));
        if let Some((root, profile)) = self.request.game_root.as_ref().zip(picked)
            && let Err(err) = set_active_profile(root, &profile.id)
        {
            log_warn!("could not make `{}` the active profile: {err}", profile.id);
            self.problem = Some(format!("{} could not be made the active profile: {err}", profile.name));
            return;
        }
        if self.chosen.set(choice).is_ok()
        {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

/// One profile in the menu, with how many of its mods are on. Returns whether it was
/// picked.
fn profile_line(ui: &mut egui::Ui, width: f32, profile: &ProfileAtHand, is_picked: bool) -> bool
{
    let colors = colors(ui);
    let (line, response) = ui.allocate_exact_size(vec2(width, LINE_HEIGHT), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_picked, &profile.name));
    let painter = ui.painter();
    let ground = if is_picked { Some(colors.chosen) } else { (response.hovered() || response.has_focus()).then_some(colors.hovered) };
    if let Some(ground) = ground
    {
        painter.rect_filled(line, CornerRadius::same(theme::CONTROL_CORNER), ground);
    }
    let middle = line.center().y;
    let count = painter.text(pos2(line.right() - 12.0, middle), Align2::RIGHT_CENTER, mods_told(profile.mods_on), FontId::proportional(theme::SMALL_SIZE), colors.muted);
    let mut name = egui::text::LayoutJob::simple_singleline(profile.name.clone(), FontId::proportional(theme::BODY_SIZE), colors.text);
    name.wrap = egui::text::TextWrapping::truncate_at_width(count.left() - line.left() - 24.0);
    let name = ui.fonts(|fonts| return fonts.layout_job(name));
    painter.galley(pos2(line.left() + 12.0, middle - name.size().y / 2.0), name, colors.text);
    return response.clicked();
}

/// The colours of one choice.
struct RowLook
{
    fill: Color32,
    edge: Stroke,
    icon: Color32,
    text: Color32,
}

impl RowLook
{
    fn of(colors: &Colors, is_main: bool, is_marked: bool) -> Self
    {
        if is_main
        {
            let fill = if is_marked { colors.accent } else { theme::mixed(colors.surface, colors.accent, 0.72) };
            return Self { fill, edge: Stroke::NONE, icon: colors.on_accent, text: colors.on_accent };
        }
        let line = Stroke::new(1.0_f32, theme::mixed(colors.line, colors.accent, 0.55));
        let (fill, edge) = if is_marked { (colors.hovered, line) } else { (Color32::TRANSPARENT, Stroke::NONE) };
        return Self { fill, edge, icon: colors.accent, text: colors.text };
    }
}

/// The name of a key on a small cap, which ends at a point.
fn paint_key(ui: &egui::Ui, right: egui::Pos2, key: &str, ink: Color32)
{
    let galley = ui.painter().layout_no_wrap(key.to_string(), FontId::proportional(theme::TINY_SIZE), ink);
    let size = Vec2::new(galley.size().x + 14.0, galley.size().y + 6.0);
    let cap = Rect::from_center_size(pos2(right.x - size.x / 2.0, right.y), size);
    let line = Stroke::new(1.0_f32, ink.gamma_multiply(0.45));
    ui.painter().rect(cap, CornerRadius::same(5), ink.gamma_multiply(0.08), line, egui::StrokeKind::Inside);
    ui.painter().galley(Align2::CENTER_CENTER.anchor_size(cap.center(), galley.size()).min, galley, ink);
}

impl eframe::App for ChoiceWindow
{
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame)
    {
        self.follow_profiles(context);
        self.follow_mouse(context);
        let is_menu_open = context.memory(|memory| return memory.any_popup_open());
        let pressed = |key: Key| return !is_menu_open && context.input(|input| return input.key_pressed(key));
        if pressed(Key::ArrowDown)
        {
            self.move_mark(true);
        }
        if pressed(Key::ArrowUp)
        {
            self.move_mark(false);
        }
        if pressed(Key::Enter) && self.can_choose(self.marked)
        {
            self.choose(context, self.marked);
        }
        if pressed(Key::Escape)
        {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        whole_window(context, |ui| self.draw(ui));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn window(profile: Option<&str>, is_run_pending: bool) -> ChoiceWindow
    {
        let request = LaunchChoiceRequest { game_name: "Some Game".to_string(), game_root: None, profile: profile.map(str::to_string), is_run_pending };
        return ChoiceWindow::new(request, Arc::default());
    }

    fn press(window: &mut ChoiceWindow, context: &egui::Context, key: Key)
    {
        let event = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(WINDOW_WIDTH, WINDOW_HEIGHT)));
        let input = egui::RawInput { events: vec![event], screen_rect, ..Default::default() };
        let mut frame = eframe::Frame::_new_kittest();
        let _ = context.run(input, |context| eframe::App::update(window, context, &mut frame));
    }

    #[test]
    fn each_choice_has_the_word_the_shim_reads()
    {
        assert_eq!(LaunchChoice::Play.word(), "last-profile");
        assert_eq!(LaunchChoice::PlayWithMap.word(), "last-profile-with-map");
        assert_eq!(LaunchChoice::PlayWithPhone.word(), "last-profile-with-phone");
        assert_eq!(LaunchChoice::Manager.word(), "manager");
        assert_eq!(LaunchChoice::NoMods.word(), "no-mods");
        assert_eq!(LaunchChoice::NoModsWithMap.word(), "no-mods-with-map");
        assert_eq!(LaunchChoice::NoModsWithPhone.word(), "no-mods-with-phone");
    }

    #[test]
    fn enter_plays_and_the_arrows_lead_to_the_other_choices()
    {
        let context = egui::Context::default();
        let mut plays = window(Some("Night"), false);
        press(&mut plays, &context, Key::Enter);
        assert_eq!(plays.chosen.get(), Some(&LaunchChoice::Play));
        let mut manages = window(Some("Night"), false);
        for key in [Key::ArrowUp, Key::ArrowDown, Key::ArrowDown, Key::Enter]
        {
            press(&mut manages, &context, key);
        }
        assert_eq!(manages.chosen.get(), Some(&LaunchChoice::PlayWithPhone));
    }

    #[test]
    fn without_a_profile_nothing_that_needs_one_can_be_chosen()
    {
        let context = egui::Context::default();
        let mut window = window(None, false);
        press(&mut window, &context, Key::ArrowUp);
        assert_eq!(window.marked, LaunchChoice::Manager);
        press(&mut window, &context, Key::Enter);
        assert_eq!(window.chosen.get(), Some(&LaunchChoice::Manager));
    }

    #[test]
    fn a_picked_profile_that_is_gone_is_told_and_nothing_is_started()
    {
        let root = crate::test_support::test_fixture_root("launch-choice");
        std::fs::create_dir_all(&root).expect("create the game folder");
        let mut window = window(Some("Night"), false);
        window.request.game_root = Some(root.clone());
        let at_hand = |id: &str| return ProfileAtHand { id: id.to_string(), name: id.to_string(), mods_on: 0 };
        window.profiles = ProfilesAtHand { all: vec![at_hand("night"), at_hand("gone")], active: Some(0), last_played: None };
        window.picked = Some(1);
        assert_eq!(window.profile_name(), Some("gone"));
        window.choose(&egui::Context::default(), LaunchChoice::Play);
        assert!(window.chosen.get().is_none() && window.problem.is_some());
        window.choose(&egui::Context::default(), LaunchChoice::NoMods);
        assert_eq!(window.chosen.get(), Some(&LaunchChoice::NoMods), "that needs no profile");
        std::fs::remove_dir_all(&root).expect("remove the game folder");
    }

    #[test]
    fn a_profile_picked_from_the_menu_is_what_enter_plays()
    {
        let root = crate::test_support::test_fixture_root("launch-pick");
        crate::workspace::ensure_state(&root).expect("make a game");
        for name in ["day", "night"]
        {
            crate::workspace::create_profile(&root, name).expect("make a profile");
        }
        let context = egui::Context::default();
        let mut window = window(None, false);
        window.request.game_root = Some(root.clone());
        for _ in 0..500
        {
            window.follow_profiles(&context);
            if !window.profiles.all.is_empty()
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(window.picked, None, "none is active for the shim, so none is picked");
        let place = window.profiles.all.iter().position(|profile| return profile.id == "night").expect("the picked profile");
        let click = |window: &mut ChoiceWindow, place: egui::Pos2| {
            let button = |pressed: bool| return egui::Event::PointerButton { pos: place, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            for events in [vec![egui::Event::PointerMoved(place)], vec![button(true)], vec![button(false)], Vec::new()]
            {
                let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(WINDOW_WIDTH, WINDOW_HEIGHT)));
                let mut frame = eframe::Frame::_new_kittest();
                let _ = context.run(egui::RawInput { events, screen_rect, ..Default::default() }, |context| eframe::App::update(window, context, &mut frame));
            }
        };
        let picker = pos2(120.0, BANNER_HEIGHT + 20.0);
        click(&mut window, picker);
        assert!(context.memory(|memory| return memory.any_popup_open()));
        let line = picker.y + PICKER_HEIGHT / 2.0 + LINE_HEIGHT * (place as f32 + 0.6); // cast: allow a place among a few
        click(&mut window, pos2(picker.x, line));
        assert_eq!((window.picked, window.marked), (Some(place), LaunchChoice::Play));
        press(&mut window, &context, Key::Enter);
        assert_eq!(window.chosen.get(), Some(&LaunchChoice::Play));
        assert_eq!(ProfilesAtHand::read(&root).active, Some(place), "it became the active one");
        std::fs::remove_dir_all(&root).expect("remove the game folder");
    }

    #[test]
    fn a_mouse_that_only_lies_there_marks_nothing()
    {
        let context = egui::Context::default();
        let mut window = window(Some("Night"), false);
        let mut lie_at = |place: egui::Pos2| {
            let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(WINDOW_WIDTH, WINDOW_HEIGHT)));
            for events in [vec![egui::Event::PointerMoved(place)], Vec::new()]
            {
                let mut frame = eframe::Frame::_new_kittest();
                let input = egui::RawInput { events, screen_rect, ..Default::default() };
                let _ = context.run(input, |context| eframe::App::update(&mut window, context, &mut frame));
            }
            return window.marked;
        };
        let last_row = pos2(WINDOW_WIDTH / 2.0, WINDOW_HEIGHT - 80.0);
        assert_eq!(lie_at(last_row), LaunchChoice::Play, "the window opened below it");
        assert_eq!(lie_at(pos2(last_row.x + 1.0, last_row.y)), LaunchChoice::Play, "the desk shook");
        assert_eq!(lie_at(pos2(last_row.x + 30.0, last_row.y)), LaunchChoice::NoModsWithPhone, "now it was moved there");
    }

    #[test]
    fn everything_has_room_in_a_window_that_cannot_be_enlarged()
    {
        const MARGIN: f32 = 8.0;
        for (profile, is_run_pending) in [(Some("Night"), false), (Some("Night"), true), (None, false)]
        {
            let mut window = window(profile, is_run_pending);
            let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(WINDOW_WIDTH, WINDOW_HEIGHT)));
            let context = egui::Context::default();
            let mut bottom = 0.0;
            // The panel itself always takes the whole window: what is below the last line
            // is where the next one would begin. The first frame has not measured the text.
            for _ in 0..2
            {
                let _ = context.run(egui::RawInput { screen_rect, ..Default::default() }, |context| {
                    whole_window(context, |ui| {
                        window.draw(ui);
                        bottom = ui.cursor().top();
                    });
                });
            }
            assert!(bottom <= WINDOW_HEIGHT - MARGIN && bottom > WINDOW_HEIGHT - 40.0, "{bottom} of {WINDOW_HEIGHT}");
        }
    }
}
