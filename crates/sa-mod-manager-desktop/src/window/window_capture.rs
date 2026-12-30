//! A developer's picture of one tab: the interface runs without a window, waits
//! until its panels have read their data and writes what it drew to a PNG. It
//! reads and saves no window preferences, and checks for no updates.

use eframe::egui;
use super::{
    AppError, CardMenu, CardOrder, ChecklistFilter, ChecklistGrouping, Duration, Instant, Leaving, MapListing, Path, PathBuf, ManagerWindow, ReviewFrom, SaveEditorTab,
    ContentCategory, FileOrder, UiPreferences, UiTab, Wish,
};
use super::{ModDetailsTab, PackageSide, resolve_initial_game_root};
use super::windowless::{Sheet, run_without_window};
use super::super::views::{open_cards, open_drawer, open_route_menu};
use crate::capabilities::world_map::pins::Hiding;
use crate::capabilities::world_map::route::{StopOrder, Travel};
use std::sync::{Arc, Mutex, PoisonError};

/// Pixels to a point, as on a screen of high resolution. `--view scale=1` draws what
/// an ordinary one shows.
const USUAL_SCALE: f32 = 2.0;
/// The scales that a screen can have.
const SCALES: std::ops::RangeInclusive<f32> = 0.5..=4.0;

/// Frames drawn after the last panel finished, so layout and textures settle.
const SETTLED_FRAMES: u32 = 4;

/// Under this name the bar at the top keeps where the menu of the games is opened.
pub(crate) const GAME_MENU: &str = "game_menu_button";

/// How long a list takes to come to rest after it was scrolled.
const SCROLLED_TIME: Duration = Duration::from_millis(700);

/// A panel that still reads after this long is pictured as it is.
const LONGEST_WAIT: Duration = Duration::from_secs(300);

/// What to picture. Every part but the output has a default.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptureRequest
{
    pub output: PathBuf,
    pub tab: Option<String>,
    pub size: Option<[f32; 2]>,
    /// View settings such as `search=ganton` or `zoom=4`; see [`apply_view`].
    pub view: Vec<(String, String)>,
}

// this lock guards one leaf value that is written once before the window closes and read once after it, so it has no ordering relationship to the workspace lock
type CaptureOutcome = Arc<Mutex<Option<Result<(), String>>>>;

pub(super) struct WindowCapture
{
    output: PathBuf,
    opened: Instant,
    /// Do not take the picture before this long, to see a change arrive.
    wait: Duration,
    /// Where the pointer is in the picture, in points from the corner.
    pointer: Option<egui::Pos2>,
    /// How far the list under the pointer is scrolled once everything is drawn, and when it was.
    scroll: Option<egui::Vec2>,
    scrolled: Option<Instant>,
    /// The picture is of the page as it is after `wait`, though it is still being read.
    is_early: bool,
    /// The menu of a route is open in the picture.
    opens_route_menu: bool,
    /// The drawer below the list of mods that is open.
    drawer: Option<String>,
    /// The cards that are unfolded, by their keys or titles.
    cards: Vec<String>,
    /// The menu of the games is to be opened, which takes a click.
    opens_game_menu: bool,
    /// What the page shows without an explanation is written down too.
    lists_unexplained: bool,
    /// How many frames of each motion are timed after the picture; none without being asked.
    pace: Option<u32>,
    /// Pixels to a point.
    scale: f32,
    settled: u32,
    is_requested: bool,
    outcome: CaptureOutcome,
}

/// Draw one picture and write it.
pub fn run_ui_capture(cli_game_root: Option<PathBuf>, request: CaptureRequest) -> Result<(), AppError>
{
    let mut preferences = UiPreferences::default();
    if let Some(tab) = &request.tab
    {
        if UiTab::from_key(tab).is_none()
        {
            let known: Vec<&str> = UiTab::ALL.iter().map(|tab| return tab.as_key()).collect();
            return Err(AppError::Usage(format!("unknown tab `{tab}`; use one of {}", known.join(", "))));
        }
        preferences.tab.clone_from(tab);
    }
    if let Some([width, height]) = request.size
    {
        preferences.width = width;
        preferences.height = height;
    }
    let game_root = resolve_initial_game_root(cli_game_root, &preferences);
    // The small window beside a game is smaller than the whole one can be.
    let size = request.size.unwrap_or_else(|| return preferences.window_size());
    let outcome = CaptureOutcome::default();
    let mut application = ManagerWindow::new(game_root, preferences);
    let mut capture = WindowCapture {
        output: request.output,
        opened: Instant::now(),
        wait: Duration::ZERO,
        pointer: None,
        scroll: None,
        scrolled: None,
        is_early: false,
        opens_route_menu: false,
        drawer: None,
        cards: Vec::new(),
        opens_game_menu: false,
        lists_unexplained: false,
        pace: None,
        scale: USUAL_SCALE,
        settled: 0,
        is_requested: false,
        outcome: outcome.clone(),
    };
    // Settled before the settings below: the first look at a game drops what
    // the panels held for another one.
    application.follow_open_game();
    for (key, value) in &request.view
    {
        apply_view(&mut application, &mut capture, key, value)?;
    }
    let unexplained = capture.lists_unexplained.then(|| return capture.output.with_extension("hints.txt"));
    let sheet = Sheet { size, scale: capture.scale, unexplained, pace: capture.pace };
    application.capture = Some(capture);
    run_without_window(&mut application, sheet).map_err(AppError::Tool)?;
    let written = outcome.lock().unwrap_or_else(PoisonError::into_inner).take();
    return match written
    {
        Some(result) => result.map_err(AppError::Tool),
        None => Err(AppError::Tool("the interface closed before its picture was taken".to_string())),
    };
}

/// Put the window into the state one `key=value` names.
fn apply_view(
    ui: &mut ManagerWindow,
    capture: &mut WindowCapture,
    key: &str,
    value: &str,
) -> Result<(), AppError>
{
    match key
    {
        "save" => ui.save_source.pick(PathBuf::from(value)),
        "marker" => ui.open_map_marker(value.to_string()),
        // The same, to see in three dimensions what it looks like there.
        "visit" => ui.visit_map_marker(value.to_string()),
        "place" => ui.map_panel.go_to_district(value.to_string()),
        // Several places at once: `Ganton+Idlewood`.
        "places" => ui.map_panel.outline_all(value.split('+').map(str::to_string).collect()),
        "boundaries" => ui.map_panel.boundaries_shown = value == "true",
        "search" =>
        {
            ui.map_panel.search = value.to_string();
            ui.completion.search = value.to_string();
            ui.content.search = value.to_string();
        }
        // What the Play page tells once somebody asked for its two checks.
        "checks" if value == "true" =>
        {
            ui.check_preflight();
            ui.preview_run_plan();
        }
        // The files of the Content page below their mods, those that several
        // mods bring, and those of one kind.
        "by-mod" => ui.content.order = if value == "true" { FileOrder::Mods } else { FileOrder::Folders },
        "only-shared" => ui.content.conflicts_only = value == "true",
        "kind" => ui.content.category = ContentCategory::parse(value).ok(),
        "zoom" => ui.map_panel.camera.zoom = view_number(key, value)?,
        "only-missing" => ui.map_panel.only_missing = value == "true",
        "now" => ui.map_panel.only_now = value == "true",
        // Planned once the map is read, from where the player saved.
        // The way through the shops where something can be bought.
        "shopping" if value == "true" => ui.map_panel.want_shopping(Vec::new()),
        "route" => ui.map_panel.route_wanted = value == "true",
        "route-from" => ui.map_panel.start_route_at(view_place(key, value)?),
        // The menu that asks what a route leads through.
        "game-menu" => capture.opens_game_menu = value == "true",
        // One of the drawers below the list of mods: setup, pairs, folders or profile.
        "drawer" => capture.drawer = Some(value.to_string()),
        // Cards that fold away: `save_sets+Trash`.
        "cards" => capture.cards = value.split('+').map(str::to_string).collect(),
        "route-menu" => capture.opens_route_menu = value == "true",
        "changes" => ui.map_panel.changes_wanted = value == "true",
        // How much is done in each district.
        "land" if value == "true" => ui.map_panel.turn_land(),
        // The other games in the comparison of land, with one of them or of their places laid over the map.
        "lay" => (ui.map_panel.other_lands.is_open, ui.map_panel.other_lands.wanted) = (true, Some(value.to_string())),
        "shares" => ui.map_panel.shares_shown = value == "true",
        // The places that belong to the selected item, by the number of their kind.
        "serving" => ui.map_panel.go_to_serving(value.parse().unwrap_or_default()),
        // What the last time of playing brought, or one so many before it.
        "session" => ui.map_panel.open_last_session(value.parse().unwrap_or_default()),
        // Shown and not kept: a picture sets no pin.
        "pin" =>
        {
            let game_root = ui.game_root();
            ui.map_panel.pins.show_unkept(&game_root, view_place(key, value)?);
        }
        "fit" => ui.map_panel.fit_wanted = value == "true",
        "list" => ui.map_panel.list_folded = value != "true",
        "markers" => ui.map_panel.listing = if value == "true" { MapListing::Markers } else { MapListing::Categories },
        "listing" =>
        {
            ui.map_panel.listing = match value
            {
                "markers" => MapListing::Markers,
                "pins" => MapListing::Pins,
                "hidden" => MapListing::Hidden,
                "places" => MapListing::Places,
                "stops" => MapListing::Stops,
                _ => MapListing::Categories,
            };
        }
        "person" => ui.map_panel.person = Some(value.to_string()),
        "character" =>
        {
            ui.map_panel.character = Some(value.to_string());
            ui.completion.character = Some(value.to_string());
        }
        "route-minutes" => ui.map_panel.route_minutes = value.parse().ok(),
        "travel" =>
        {
            let travel = Travel::from_id(value);
            ui.map_panel.travel = travel.ok_or_else(|| return AppError::Usage(format!("there is no way to travel called `{value}`")))?;
        }
        "order" =>
        {
            let order = StopOrder::from_id(value);
            ui.map_panel.order = order.ok_or_else(|| return AppError::Usage(format!("there is no order of stops called `{value}`")))?;
        }
        "region" =>
        {
            ui.map_panel.region = Some(value.to_string());
            ui.completion.region = Some(value.to_string());
        }
        "closed" => ui.map_panel.closed_hidden = value != "true",
        // Shown and not kept, as with `pin`.
        "fade" | "conceal" =>
        {
            let (category, item) = category_and_item(key, value)?;
            let hiding = if key == "fade" { Hiding::Faded } else { Hiding::Invisible };
            let game_root = ui.game_root();
            ui.map_panel.pins.hide_unkept(&game_root, category, item, hiding);
        }
        "dimmed" => ui.map_panel.dimmed = value == "true",
        "satellite" => ui.map_panel.satellite.is_wanted = value == "true",
        // How the tiles are kept on the graphics card: `lossless`, `bc7`, `bc7-fast` or `bc1`.
        "tiles" => ui.map_panel.textures = super::MapTextures::with_storage(value).map_err(|why| return AppError::Usage(why))?,
        // How thumbnails are kept: `full`, `half` or `quarter`.
        "thumbnails" => ui.thumbnails = crate::state::ThumbnailCache::with_strategy(value).map_err(|why| return AppError::Usage(why))?,
        // The world in three dimensions, turned and leaning by so many degrees.
        "flight" if ui.map_panel.flight.is_wanted != (value == "true") => ui.map_panel.flight.turn(),
        "heading" => ui.map_panel.flight.wanted.heading = view_number(key, value)?.to_radians(),
        "tilt" => ui.map_panel.flight.wanted.tilt = view_number(key, value)?.to_radians(),
        "icons" => ui.map_panel.icons_hidden = value != "true",
        "turf" => ui.map_panel.turf_hidden = value != "true",
        // The player of a running game at `x,y`, facing so many degrees clockwise from north.
        "live" =>
        {
            let numbers: Vec<f64> = value.split(',').filter_map(|number| return number.parse().ok()).collect();
            if let [x, y, facing @ ..] = numbers.as_slice()
            {
                let facing = facing.first().map(|degrees| return degrees.to_radians());
                ui.map_panel.pose_player([*x, *y], facing.map(|angle| return [angle.sin(), angle.cos()]));
            }
        }
        // The map goes along with them.
        "follow" => ui.map_panel.follow_wanted = value == "true",
        // The way of a planned route is shown, and stands still after so many stops, such as 2.5.
        "ride" => ui.map_panel.ride_wanted = Some(view_number(key, value)?),
        // One of this category was just picked up in the running game.
        "picked" => ui.map_panel.picked_wanted = Some(value.to_string()),
        "unexplored" => ui.map_panel.unseen_covered = value == "true",
        "options" => ui.map_panel.options_wanted = value == "true",
        "people" => ui.map_panel.people_wanted = value == "true",
        // The card about the map on a phone; with `on` the page is there, for this PC alone.
        "phone" =>
        {
            ui.phone_map.is_card_open = true;
            if value == "on" && let Some(address) = ui.phone_map.open_for_this_pc()
            {
                println!("{address}");
            }
        }
        "card-menu" =>
        {
            ui.map_panel.card_menu_wanted = Some(match value
            {
                "hiding" => CardMenu::Hiding,
                "more" => CardMenu::More,
                _ => return Err(AppError::Usage(format!("`{value}` is no menu of a card: hiding or more"))),
            });
        }
        "names" => ui.map_panel.names_hidden = value != "true",
        "grouped" => ui.map_panel.ungrouped = value != "true",
        "calibrating" => ui.map_panel.calibrating = value == "true",
        "hide" =>
        {
            ui.map_panel.hidden_categories.insert(value.to_string());
        }
        "expand" =>
        {
            ui.completion.expanded.insert(value.to_string());
            ui.completion.just_opened = Some(value.to_string());
        }
        "fold" =>
        {
            ui.completion.folded.insert(value.to_string());
        }
        // The small window beside a game, as it would be drawn.
        "beside" if value == "true" => ui.go_beside_game(&egui::Context::default()),
        // As if the game ran and had left the screen.
        "minimized-game" if value == "true" => ui.game_watch.show_as_minimized(),
        "goal" =>
        {
            ui.completion.goals.insert(value.to_string());
        }
        "show" =>
        {
            ui.completion.filter = match value
            {
                "now" => ChecklistFilter::Now,
                "ending" => ChecklistFilter::Ending,
                "missed" => ChecklistFilter::Missed,
                "all" => ChecklistFilter::All,
                "done" => ChecklistFilter::Done,
                _ => ChecklistFilter::ToDo,
            };
        }
        "counted" => ui.completion.counted_only = value == "true",
        "nearest-first" => ui.completion.nearest_first = value == "true",
        "by-number" => ui.completion.numbers_listed = value == "false",
        "card-order" => ui.completion.order = CardOrder::from_id(value),
        "history" => ui.completion.history.chosen = Some(value == "true"),
        "group" =>
        {
            (ui.completion.grouping, ui.map_panel.nearest_first) = match value
            {
                "district" => (ChecklistGrouping::Area, false),
                "region" => (ChecklistGrouping::Region, false),
                "nearest" => (ChecklistGrouping::Nearest, true),
                "story" => (ChecklistGrouping::Story, false),
                "person" => (ChecklistGrouping::Person, false),
                _ => (ChecklistGrouping::Category, false),
            };
        }
        // Ticked and not written: a picture changes no save.
        "tick" | "untick" =>
        {
            let (category, item) = category_and_item(key, value)?;
            let save = ui.save_source.request(&ui.game_root()).read().map_err(AppError::Usage)?;
            let wish = Wish { done: key == "tick", is_done: key != "tick" };
            ui.protection.allow(save.label.place.clone(), false);
            ui.stage_mark(&save.label, category, item, wish);
        }
        // The questions about a save. None of them writes: that takes a click.
        "ask-to-change" =>
        {
            let save = ui.save_source.request(&ui.game_root()).read().map_err(AppError::Usage)?;
            ui.turn_protection(&save.label.place, &save.label.file_name());
        }
        "review" => ui.review_staged(if value == "editor" { ReviewFrom::Editor } else { ReviewFrom::Marks }, None),
        "review-agreed" => ui.agree_to_all_risks(),
        "leaving" =>
        {
            ui.leaving.question = Some(if value == "editor" { Leaving::Editor } else { Leaving::Manager });
        }
        "editor" => match (value, ui.save_source.newest(&ui.game_root()).read())
        {
            // The save the profile goes on from, wherever it lies.
            ("newest", Ok(save)) => ui.open_save_editor_for(&save.label.place, &save.label.path),
            ("newest", Err(message)) => return Err(AppError::Usage(message)),
            _ => ui.open_save_editor_for(&PathBuf::from(value).into(), Path::new(value)),
        },
        "bytes" => ui.bytes.open(Path::new(value))?,
        "bytes-picture-from" =>
        {
            let from = u64::from_str_radix(value, 16).map_err(|err| return AppError::Usage(err.to_string()))?;
            ui.bytes.look("bytes-side", "picture")?;
            ui.bytes.begin_picture_at(from);
            ui.bytes.picture.zoom = 3.0;
        }
        "bytes-table" => ui.bytes.use_table(Path::new(value))?,
        "bytes-script" =>
        {
            ui.bytes.look("bytes-side", "script")?;
            ui.bytes.run_script(&egui::Context::default(), Path::new(value), Vec::new())?;
        }
        "bytes-in-folder" =>
        {
            let (sought, folder) = value.split_once('|').unwrap_or((value, "."));
            (ui.bytes.search_kind, ui.bytes.search) = ("text".to_string(), sought.to_string());
            ui.bytes.find_in_many(&egui::Context::default(), Path::new(folder), Some(PathBuf::from(folder)))?;
        }
        "bytes-at" | "bytes-mark" | "bytes-follow" | "bytes-side" | "bytes-find" | "bytes-type" | "bytes-against" | "bytes-names" | "bytes-template" => ui.bytes.look(key, value)?,
        "memory-place" => ui.memory.place = value.to_string(),
        "memory-loaded" => ui.memory.looks_loaded_at_once = true,
        "memory-list" => ui.memory.things.list = Some(value.to_string()),
        "memory-listed" =>
        {
            ui.memory.place = value.to_string();
            ui.memory.place_side = super::PlaceSide::Listed;
            ui.memory.asks_at_once = true;
        }
        "memory-search" => ui.memory.table_search = value.to_string(),
        "editor-names" => ui.save_editor.named_search = value.to_string(),
        "editor-search" =>
        {
            ui.save_editor.tab = SaveEditorTab::Fields;
            ui.save_editor.search = value.to_string();
        }
        "editor-item" =>
        {
            let (category, item) = category_and_item(key, value)?;
            ui.show_item_in_editor(category, item);
        }
        "editor-raw" if value == "true" => ui.save_editor.tab = SaveEditorTab::Raw,
        "editor-raw" => ui.save_editor.show_in_bytes(value),
        // Staged and not written, as with `tick`.
        "editor-set" | "editor-preset" =>
        {
            if let Some(loaded) = &ui.save_editor.loaded
            {
                ui.protection.allow(loaded.place.clone(), false);
            }
            if key == "editor-set" { ui.stage_in_editor(value)? } else { ui.stage_preset_in_editor(value)? }
        }
        "editor-changed" => ui.save_editor.only_changed = value == "true",
        "editor-compare" =>
        {
            ui.save_editor.tab = SaveEditorTab::Compare;
            ui.save_editor.comparison.choose(PathBuf::from(value).into(), PathBuf::from(value));
        }
        "mod" => ui.open_mod_details(value),
        "loader-folder" => ui.content.ladder_pick = Some(value.to_string()),
        // Several packages at once: one `package=` for each. The first is looked at.
        "package" =>
        {
            let first = ui.import.picked.clone();
            ui.bring_packages(vec![PathBuf::from(value)]);
            ui.import.picked = first.or_else(|| return ui.import.picked.take());
        }
        // The folder whose packages are listed. That of the user is never looked into.
        "downloads" => ui.import.downloads.folder = Some(PathBuf::from(value)),
        "package-side" =>
        {
            let side = match value
            {
                "files" => PackageSide::Files,
                "left-out" => PackageSide::LeftOut,
                "texts" => PackageSide::Texts,
                "advice" => PackageSide::Advice,
                "steps" => PackageSide::Steps,
                _ => return Err(AppError::Usage(format!("`{value}` is nothing that a package shows"))),
            };
            for package in &mut ui.import.packages
            {
                package.side = side;
            }
        }
        "finding" => ui.open_finding(value),
        "mod-tab" =>
        {
            let tab = match value
            {
                "overview" => ModDetailsTab::Overview,
                "files" => ModDetailsTab::Files,
                "conflicts" => ModDetailsTab::Conflicts,
                "roots" => ModDetailsTab::Roots,
                "versions" => ModDetailsTab::Versions,
                "steps" => ModDetailsTab::Steps,
                "readme" => ModDetailsTab::Readme,
                "notes" => ModDetailsTab::Notes,
                _ => return Err(AppError::Usage(format!("`{value}` is no tab of a mod's details"))),
            };
            if let Some(details) = &mut ui.mod_info
            {
                details.tab = tab;
            }
        }
        "light" => ui.dark_mode = value != "true",
        "short-hints" => ui.short_hints = value == "true",
        // Beside the picture, in a file of its own.
        "unexplained" => capture.lists_unexplained = value == "true",
        // So many frames are timed at rest, dragged and zoomed, and the times are printed.
        "pace" => capture.pace = Some(value.parse().map_err(|_| return AppError::Usage(format!("`{value}` is no number of frames")))?),
        "find" =>
        {
            ui.open_finder();
            ui.finder.search = value.to_string();
        }
        "pointer" => capture.pointer = Some(view_point(key, value)?),
        "scroll" => capture.scroll = Some(view_point(key, value)?.to_vec2()),
        "scale" =>
        {
            let scale = view_number(key, value)?;
            if !SCALES.contains(&scale)
            {
                return Err(AppError::Usage(format!("view setting `scale` goes from {} to {}, not `{value}`", SCALES.start(), SCALES.end())));
            }
            capture.scale = scale;
        }
        "early" => capture.is_early = value == "true",
        "wait" => capture.wait = Duration::from_secs_f32(view_number(key, value)?),
        _ => return Err(AppError::Usage(format!("unknown view setting `{key}`"))),
    }
    return Ok(());
}

fn category_and_item<'v>(key: &str, value: &'v str) -> Result<(&'v str, &'v str), AppError>
{
    return value
        .split_once(':')
        .ok_or_else(|| return AppError::Usage(format!("view setting `{key}` needs category:item, not `{value}`")));
}

/// A place of the world out of the value of a view setting.
fn view_place(key: &str, value: &str) -> Result<[f64; 2], AppError>
{
    let (x, y) = value.split_once(',').unwrap_or_default();
    return match (x.trim().parse(), y.trim().parse())
    {
        (Ok(x), Ok(y)) => Ok([x, y]),
        _ => Err(AppError::Usage(format!("view setting `{key}` needs a place as X,Y, not `{value}`"))),
    };
}

fn view_number(key: &str, value: &str) -> Result<f32, AppError>
{
    return value
        .parse::<f32>()
        .ok()
        .filter(|number| return number.is_finite() && *number >= 0.0)
        .ok_or_else(|| return AppError::Usage(format!("view setting `{key}` needs a number, not `{value}`")));
}

fn view_point(key: &str, value: &str) -> Result<egui::Pos2, AppError>
{
    let (x, y) = value
        .split_once(',')
        .ok_or_else(|| return AppError::Usage(format!("view setting `{key}` needs a place as X,Y, not `{value}`")))?;
    return Ok(egui::pos2(view_number(key, x.trim())?, view_number(key, y.trim())?));
}

impl WindowCapture
{
    /// Hold the pointer where the picture wants it.
    pub(super) fn hold_pointer(&mut self, context: &egui::Context, input: &mut egui::RawInput)
    {
        if self.opens_game_menu
            && let Some(at) = context.data(|data| return data.get_temp::<egui::Pos2>(egui::Id::new(GAME_MENU)))
        {
            self.opens_game_menu = false;
            let button = |pressed: bool| {
                return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            };
            input.events.extend([egui::Event::PointerMoved(at), button(true), button(false)]);
        }
        input.events.extend(self.pointer.map(egui::Event::PointerMoved));
        if self.settled > SETTLED_FRAMES && let Some(way) = self.scroll.take()
        {
            input.events.push(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(-way.x, -way.y), modifiers: egui::Modifiers::NONE });
            self.scrolled = Some(Instant::now());
        }
    }

    /// Whether a list is still to be scrolled, or on its way.
    fn is_scrolling(&self) -> bool
    {
        return self.scroll.is_some() || self.scrolled.is_some_and(|since| return since.elapsed() < SCROLLED_TIME);
    }
}

impl ManagerWindow
{
    /// Whether this window is only drawn for a developer's picture.
    pub(crate) fn is_picture(&self) -> bool
    {
        return self.capture.is_some();
    }

    /// Take the picture once the panels have settled, and close after it.
    pub(super) fn tick_capture(&mut self, context: &egui::Context)
    {
        if self.capture.as_ref().is_some_and(|capture| return capture.opens_route_menu)
        {
            open_route_menu(context);
        }
        if let Some(capture) = &self.capture
        {
            open_cards(context, &capture.cards);
        }
        if let Some(name) = self.capture.as_ref().and_then(|capture| return capture.drawer.as_deref())
        {
            open_drawer(context, name);
        }
        let is_busy = self.task.is_some()
            || self.health_check.is_running()
            || self.profile_check.is_running()
            || self.crash_watch.is_running()
            || self.shared_files.is_running()
            || (self.tab == UiTab::Import && self.import.is_working())
            || self.content.scan.is_running()
            || self.save_titles.is_loading()
            || self.saved_spots.is_loading()
            || self.completion.is_loading()
            || self.completion.is_placing()
            || self.completion.history.is_loading()
            || self.completion.since.is_loading()
            || self.map_panel.is_loading()
            || self.map_panel.is_planning()
            || self.art.is_loading()
            || self.shelf.is_loading()
            || self.map_panel.is_sharpening()
            || (self.tab == UiTab::Map && self.map_panel.satellite.is_coming())
            || (self.tab == UiTab::Map && self.map_panel.flight.is_wanted && self.map_panel.flight.failure().is_none() && self.map_panel.flight.is_coming())
            || self.map_panel.changes_wanted
            || (self.tab == UiTab::Map && self.map_panel.is_waiting_for_session())
            || (self.map_panel.shares_shown && self.map_panel.map.as_ref().is_some_and(|map| return !map.has_all_boundaries()))
            || (self.map_panel.land_shown && self.map_panel.map.as_ref().is_some_and(|map| return map.land_area().is_none()))
            || self.map_panel.textures.is_waiting()
            || self.map_panel.other_lands.is_measuring()
            || self.game_icons.is_waiting()
            || self.map_panel.glide.is_moving(self.map_panel.camera)
            || self.save_editor.comparison.is_loading()
            || (self.tab == UiTab::Memory && self.memory.is_loading())
            || (self.tab == UiTab::Bytes && (self.bytes.templates.is_busy() || self.bytes.texts.is_busy() || self.bytes.survey.is_busy() || self.bytes.inner.is_busy() || self.bytes.following.is_busy() || self.bytes.rows.is_busy() || self.bytes.named.is_busy() || self.bytes.offered.is_busy()));
        let Some(capture) = &mut self.capture else
        {
            return;
        };
        context.request_repaint();
        let picture = context.input(|input| {
            return input.events.iter().find_map(|event| match event
            {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            });
        });
        if let Some(picture) = picture
        {
            let written = write_png(&capture.output, &picture);
            *capture.outcome.lock().unwrap_or_else(PoisonError::into_inner) = Some(written);
            context.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let elapsed = capture.opened.elapsed();
        capture.settled = if is_busy { 0 } else { capture.settled.saturating_add(1) };
        let is_settled = capture.is_early || (capture.settled > SETTLED_FRAMES && !capture.is_scrolling());
        let is_ready = is_settled && elapsed >= capture.wait;
        if !capture.is_requested && (is_ready || elapsed >= LONGEST_WAIT)
        {
            capture.is_requested = true;
            context.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
    }
}

fn write_png(output: &Path, picture: &egui::ColorImage) -> Result<(), String>
{
    let pixels: Vec<u8> = picture.pixels.iter().flat_map(|pixel| return pixel.to_array()).collect();
    let width = u32::try_from(picture.width()).map_err(|err| return err.to_string())?;
    let height = u32::try_from(picture.height()).map_err(|err| return err.to_string())?;
    let Some(image) = image::RgbaImage::from_raw(width, height, pixels) else
    {
        return Err("the window's picture has no pixels".to_string());
    };
    return image
        .save_with_format(output, image::ImageFormat::Png)
        .map_err(|err| return format!("write {}: {err}", output.display()));
}
