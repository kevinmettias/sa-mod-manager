//! One search over everything: the pages and commands, the checklist and its
//! places on the map, the values of the save, the mods, the profiles and the
//! games. Ctrl+K opens it over any page.

use eframe::egui::{self, Align, Align2, CornerRadius, Key, Layout, Margin, Modifiers, Rect, Sense, Stroke, Vec2, pos2, vec2};
use self::findable::{Command, Entry, Found, Goal, Kind, MOST_RECENT, Sign, find, of_checklist, of_files, of_hints, of_library, of_save};
use self::matching::{found_letters, plain};
use super::motion::time_for;
use super::cards::overline;
use super::completion_tab::map_link;
use super::game_facts::GameFacts;
use super::hint::{Explained, Said};
use super::hints;
use super::icons::Icon;
use super::mod_tile::paint_mod_tile;
use super::navigation::{page_hint, page_look, shortcut_of};
use crate::state::UiTab;
use crate::theme::{self, colors};
use crate::window::{ChecklistFilter, ChecklistGrouping, LibrarySide, ManagerWindow, SavePlace};
use std::path::PathBuf;

mod findable;
mod matching;

const WIDTH: f32 = 720.0;

/// How far the search is below the upper edge of the window.
const TOP: f32 = 84.0;

const FIELD_HEIGHT: f32 = 54.0;
const FIELD_FONT: f32 = 18.0;
const ROW_HEIGHT: f32 = 38.0;
const FOOT_HEIGHT: f32 = 34.0;
const TILE: f32 = 24.0;

/// How long the highlight takes from one line to another, in seconds.
const GLIDE: f32 = 0.09;

/// The room at both sides of what the search shows.
const SIDE: f32 = 14.0;

/// How much of the window the list may take.
const LIST_SHARE: f32 = 0.6;

/// The field in the bar at the top that opens the search.
const OPENER_WIDTH: f32 = 380.0;
const LEAST_OPENER: f32 = 170.0;
const OPENER_HEIGHT: f32 = 30.0;

/// What the keys ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pressed
{
    down: usize,
    up: usize,
    enter: bool,
    /// Enter with Shift, which leads to the checklist and not to the map.
    lists: bool,
}

impl Pressed
{
    /// Taken before the field sees them: there the arrows move nothing.
    fn take(context: &egui::Context) -> Self
    {
        return context.input_mut(|input| {
            let lists = input.consume_key(Modifiers::SHIFT, Key::Enter);
            return Self {
                down: input.count_and_consume_key(Modifiers::NONE, Key::ArrowDown),
                up: input.count_and_consume_key(Modifiers::NONE, Key::ArrowUp),
                enter: lists || input.consume_key(Modifiers::NONE, Key::Enter),
                lists,
            };
        });
    }

    /// The line that is chosen after these keys. Past the last one comes the
    /// first again.
    fn chosen(self, before: usize, lines: usize) -> usize
    {
        let Some(last) = lines.checked_sub(1) else
        {
            return 0;
        };
        let mut chosen = before.min(last);
        for _ in 0..self.down
        {
            chosen = if chosen == last { 0 } else { chosen.saturating_add(1) };
        }
        for _ in 0..self.up
        {
            chosen = chosen.checked_sub(1).unwrap_or(last);
        }
        return chosen;
    }
}

/// The line that leads where the chosen one did. It keeps its place unless the
/// lines moved: what was opened before is listed twice.
fn line_of(goals: &[&Goal], line: usize, chosen: Option<&str>) -> usize
{
    let Some(chosen) = chosen else
    {
        return line;
    };
    if goals.get(line).is_some_and(|goal| return goal.key() == chosen)
    {
        return line;
    }
    return goals.iter().position(|goal| return goal.key() == chosen).unwrap_or(line);
}

/// What a page is for, which finds it as well.
fn about(tab: UiTab) -> &'static str
{
    return match tab
    {
        UiTab::Home | UiTab::Profiles => "What to do next, and what the mods and the game need",
        UiTab::Mods => "Every imported mod",
        UiTab::Content => "The files of the profile's mods, by category",
        UiTab::Loader => "Folder priorities",
        UiTab::Import => "Add mods from archives and folders",
        UiTab::Run => "Launch options, presets, patches and cleanup",
        UiTab::Telemetry => "What happened so far, run by run and mod by mod",
        UiTab::Health => "Findings and repairs, updates, trash and backups",
        UiTab::Saves => "Edit, compare and restore saves",
        UiTab::Completion => "What is left for a true 100%",
        UiTab::Map => "Where everything is, and routes through it",
        UiTab::Steam => "Play time, achievements, and what Steam keeps about the game",
        UiTab::Game => "Every game on this computer, and the folders of the open one",
        UiTab::Bytes => "Any file as bytes, to look at, search and change",
        UiTab::Memory => "The values of the running game, to look at, hold and change",
    };
}

impl ManagerWindow
{
    /// The search while it is open.
    pub(crate) fn finder(&mut self, context: &egui::Context)
    {
        if !self.finder.is_open
        {
            return;
        }
        // A question can come up behind it, about the game that is open.
        if self.is_asking()
        {
            self.finder.is_open = false;
            return;
        }
        let game_root = self.game_root();
        // Its items are found on every page, so it is read here as well.
        self.completion.follow(context, &self.save_source, &game_root);
        let found = with_lists(find(self.findable(context), &self.finder.search, &self.finder.recent));
        let goals: Vec<&Goal> = found.iter().flat_map(|found| return &found.entries).map(|entry| return &entry.goal).collect();
        let pressed = Pressed::take(context);
        self.finder.was_moved = pressed.down.saturating_add(pressed.up) > 0;
        let line = line_of(&goals, self.finder.chosen, self.finder.chosen_goal.as_deref());
        self.finder.chosen = pressed.chosen(line, goals.len());
        if self.finder.was_moved
        {
            self.finder.chosen_goal = goals.get(self.finder.chosen).map(|goal| return goal.key());
        }
        let mut followed = None;
        let id = egui::Id::new("finder");
        let screen = context.screen_rect();
        let fill = theme::Colors::of(&context.style().visuals).surface;
        let area = egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0.0, TOP.min(screen.height() * 0.1)));
        let frame = egui::Frame::window(&context.style()).fill(fill).inner_margin(Margin::ZERO);
        let modal = egui::Modal::new(id).area(area).frame(frame).show(context, |ui| {
            ui.set_width(WIDTH.min(screen.width() - 32.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            self.finder_field(ui);
            separator(ui);
            let most = screen.height() * LIST_SHARE - FIELD_HEIGHT - FOOT_HEIGHT;
            egui::ScrollArea::vertical().max_height(most.max(ROW_HEIGHT * 3.0)).auto_shrink([false, true]).show(ui, |ui| {
                ui.add_space(6.0);
                followed = self.finder_lines(ui, &found);
                ui.add_space(8.0);
            });
            separator(ui);
            foot(ui);
        });
        let chosen = found.iter().flat_map(|found| return &found.entries).nth(self.finder.chosen);
        let goal = if pressed.enter { chosen.map(|entry| return entry.goal.clone()) } else { followed };
        if let Some(goal) = goal
        {
            self.follow_goal(context, goal, pressed.lists);
        }
        else if modal.should_close()
        {
            self.finder.is_open = false;
        }
    }

    fn finder_field(&mut self, ui: &mut egui::Ui)
    {
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), FIELD_HEIGHT), Sense::hover());
        let colors = colors(ui);
        Icon::Search.paint(ui.painter(), pos2(area.left() + SIDE + 9.0, area.center().y), 18.0, colors.muted);
        let room = Rect::from_min_max(pos2(area.left() + SIDE + 32.0, area.top()), pos2(area.right() - SIDE, area.bottom()));
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(Layout::left_to_right(Align::Center)));
        let field = egui::TextEdit::singleline(&mut self.finder.search)
            .frame(false)
            .font(egui::FontId::proportional(FIELD_FONT))
            .desired_width(f32::INFINITY)
            .hint_text("Search pages, items, places, mods and profiles");
        let field = inside.add(field);
        if field.changed()
        {
            self.finder.chosen = 0;
            self.finder.chosen_goal = None;
        }
        // Nothing else here takes the keyboard.
        field.request_focus();
    }

    /// The lines under their headings. Returns what was clicked.
    fn finder_lines(&mut self, ui: &mut egui::Ui, found: &[Found]) -> Option<Goal>
    {
        let search = plain(&self.finder.search);
        let mut clicked = None;
        // Below the lines, and known only once they are laid out.
        let highlight = ui.painter().add(egui::Shape::Noop);
        let top = ui.cursor().top();
        let mut line = 0usize;
        for kind in found
        {
            ui.horizontal(|ui| {
                ui.set_height(26.0);
                ui.add_space(SIDE);
                overline(ui, kind.kind.title());
            });
            for entry in &kind.entries
            {
                let is_chosen = line == self.finder.chosen;
                let response = entry_line(ui, entry, &search, is_chosen);
                if is_chosen
                {
                    // It glides from line to line, and keeps still while the list scrolls.
                    let offset = ui.ctx().animate_value_with_time(egui::Id::new("finder_highlight"), response.rect.top() - top, time_for(ui.ctx(), GLIDE));
                    let area = Rect::from_min_size(pos2(response.rect.left(), top + offset), response.rect.size()).shrink2(vec2(6.0, 1.0));
                    let corner = CornerRadius::same(theme::CONTROL_CORNER);
                    ui.painter().set(highlight, egui::Shape::rect_filled(area, corner, colors(ui).chosen));
                }
                if is_chosen && self.finder.was_moved
                {
                    ui.scroll_to_rect(response.rect.expand2(vec2(0.0, 30.0)), None);
                }
                // A list that moves under a pointer at rest chooses nothing.
                if response.hovered() && ui.input(|input| return input.pointer.delta() != Vec2::ZERO)
                {
                    self.finder.chosen = line;
                    self.finder.chosen_goal = Some(entry.goal.key());
                }
                if response.clicked()
                {
                    clicked = Some(entry.goal.clone());
                }
                line = line.saturating_add(1);
            }
        }
        let is_reading = self.completion.is_loading();
        if is_reading || found.is_empty()
        {
            ui.horizontal(|ui| {
                ui.set_height(ROW_HEIGHT);
                ui.add_space(SIDE);
                if is_reading
                {
                    ui.spinner();
                }
                let text = if is_reading { "Reading the checklist\u{2026}".to_string() } else { format!("Nothing is called \u{201c}{}\u{201d}.", self.finder.search.trim()) };
                ui.label(theme::muted(ui, text));
            });
        }
        return clicked;
    }

    /// Everything that the search can lead to.
    fn findable(&mut self, context: &egui::Context) -> Vec<Entry>
    {
        let facts = GameFacts::of(context, &self.inputs.game_root);
        let library = self.library_entries();
        let open = self.game_root();
        self.shelf.find(context, &open);
        let mut entries: Vec<Entry> = UiTab::ALL
            .into_iter()
            .filter(|tab| return *tab != UiTab::Profiles && (*tab != UiTab::Loader || facts.loader.is_some()))
            .map(|tab| {
                let (icon, name) = page_look(tab);
                let name = if tab == UiTab::Loader { facts.loader.as_deref().unwrap_or(name) } else { name };
                let mut entry = Entry::new((Kind::Page, Goal::Page(tab)), Sign::Icon(icon), name, about(tab));
                entry.end = shortcut_of(tab).unwrap_or_default();
                return entry;
            })
            .collect();
        entries.extend(self.findable_commands());
        if let Some(checklist) = &self.completion.checklist
        {
            entries.extend(of_checklist(checklist));
            entries.extend(of_save(&checklist.named_values));
        }
        let in_profile = |id: &str| return self.state.mods.iter().any(|item| return item.in_selected_profile && item.config.id == id);
        entries.extend(of_library(&library, in_profile));
        let index = self.content.index.as_ref();
        entries.extend(of_files(&facts.kinds, |kind| return index.map(|index| return index.category_count(kind))));
        for profile in &self.state.profiles
        {
            let told = self.profile_description(profile).unwrap_or_default();
            let goal = (Kind::Profile, Goal::Profile(profile.clone()));
            let mut entry = Entry::new(goal, Sign::Icon(Icon::Person), self.profile_label(profile), told);
            entry.words = format!("{profile} profile");
            entry.is_done = *profile == self.selected_profile;
            entry.end = if entry.is_done { "in use".to_string() } else { String::new() };
            entries.push(entry);
        }
        for game in self.shelf.games().iter().filter(|game| return game.is_there)
        {
            let root = game.root.display().to_string();
            let mut entry = Entry::new((Kind::Game, Goal::Game(root.clone())), Sign::Icon(Icon::Game), &game.name, &root);
            entry.is_done = game.root == open;
            entry.end = if entry.is_done { "open".to_string() } else { String::new() };
            entries.push(entry);
        }
        entries.extend(of_hints());
        return entries;
    }

    /// The save whose values are found here.
    fn save_of_checklist(&self) -> Option<(SavePlace, PathBuf)>
    {
        let save = &self.completion.checklist.as_ref()?.save;
        return Some((save.place.clone(), save.path.clone()));
    }

    fn findable_commands(&self) -> Vec<Entry>
    {
        let command = |command: Command, icon: Icon, name: &str, told: String| {
            return Entry::new((Kind::Command, Goal::Command(command)), Sign::Icon(icon), name, told);
        };
        let mut commands = Vec::new();
        if !self.is_busy()
        {
            let tool = self.selected_run_target.checked_sub(1).and_then(|index| return self.executables.get(index));
            let name = tool.map_or_else(|| return "Start the game".to_string(), |tool| return format!("Run {}", tool.name));
            let through = if self.steam_launcher().is_some() { "Through Steam, with" } else { "With" };
            let told = if tool.is_some() { String::new() } else { format!("{through} the profile {}", self.profile_label(&self.selected_profile)) };
            commands.push(command(Command::StartGame, Icon::Play, &name, told));
        }
        if self.completion.checklist.as_ref().is_some_and(|checklist| return !checklist.mapped.is_empty())
        {
            commands.push(command(Command::PlanRoute, Icon::Route, "Plan a route", "Through what you can do now".to_string()));
        }
        let mut again = command(Command::ReadAgain, Icon::Reload, "Read everything again", "Profiles, mods and the state from disk".to_string());
        again.end = "Ctrl+R".to_string();
        commands.push(again);
        let (icon, name) = if self.dark_mode { (Icon::Sun, "Light appearance") } else { (Icon::Moon, "Dark appearance") };
        commands.push(command(Command::ChangeLook, icon, name, "How the window looks".to_string()));
        return commands;
    }

    fn follow_goal(&mut self, context: &egui::Context, goal: Goal, lists: bool)
    {
        self.finder.is_open = false;
        if let Some(mark) = goal.mark()
        {
            self.finder.recent.retain(|other| return *other != mark);
            self.finder.recent.insert(0, mark);
            self.finder.recent.truncate(MOST_RECENT);
        }
        if !matches!(goal, Goal::Command(Command::ChangeLook))
        {
            // The details of a mod would lie over what was looked for.
            self.mod_info = None;
        }
        match goal
        {
            Goal::Page(tab) | Goal::Explained(tab, _) => self.tab = tab,
            Goal::Command(Command::StartGame) => self.run_selected_target(context),
            Goal::Command(Command::PlanRoute) =>
            {
                let has_story = self.completion.checklist.as_ref().is_some_and(|checklist| return checklist.report.story.is_some());
                self.map_panel.region = None;
                self.plan_route_through_the_rest(has_story);
            }
            Goal::Command(Command::ReadAgain) => self.refresh(),
            Goal::Command(Command::ChangeLook) => self.dark_mode = !self.dark_mode,
            Goal::Item { category, item, is_on_map, .. } if is_on_map && !lists =>
            {
                let link = self.completion.checklist.as_ref().map(|checklist| return map_link(checklist, &category, &item));
                self.open_map_marker(link.unwrap_or_default());
            }
            Goal::Item { name, .. } => self.list_in_checklist(name),
            Goal::Category(category) =>
            {
                self.list_in_checklist(String::new());
                self.completion.expanded.clear();
                self.completion.expanded.insert(category.clone());
                self.completion.just_opened = Some(category);
            }
            Goal::Value(address) =>
            {
                if let Some((place, shown)) = self.save_of_checklist()
                {
                    self.open_save_editor_on(&place, &shown, &address);
                }
            }
            Goal::List(Kind::Value) =>
            {
                if let Some((place, shown)) = self.save_of_checklist()
                {
                    self.open_save_editor_for(&place, &shown);
                    let search = self.finder.search.trim().to_string();
                    self.save_editor.search_named(search);
                }
            }
            Goal::Place { name, is_region } if lists =>
            {
                self.list_in_checklist(if is_region { String::new() } else { name.clone() });
                self.completion.region = is_region.then_some(name);
            }
            Goal::Place { name, is_region } =>
            {
                // Nothing would be shown there while the map keeps to another place.
                self.map_panel.search.clear();
                self.map_panel.region = is_region.then(|| return name.clone());
                self.map_panel.go_to_district(name);
                self.tab = UiTab::Map;
            }
            Goal::Mod(id) => self.open_mod_details(&id),
            Goal::Files(kind) =>
            {
                self.content.search.clear();
                self.content.conflicts_only = false;
                self.content.category = Some(kind);
                self.tab = UiTab::Content;
            }
            Goal::Profile(profile) =>
            {
                if self.selected_profile != profile
                {
                    self.selected_profile = profile;
                    self.refresh();
                }
            }
            Goal::Game(root) =>
            {
                self.inputs.game_root = root;
                self.inputs.variant.clear();
                self.refresh();
            }
            Goal::List(Kind::Mod) =>
            {
                self.library.search = self.finder.search.trim().to_string();
                self.library.side = LibrarySide::All;
                self.tab = UiTab::Mods;
            }
            Goal::List(Kind::Files) => self.tab = UiTab::Content,
            Goal::List(_) => self.list_in_checklist(self.finder.search.trim().to_string()),
        }
    }

    /// Lead the map through all that is left in its region, or through what can
    /// be done now where the save tells how far the story is.
    pub(super) fn plan_route_through_the_rest(&mut self, has_story: bool)
    {
        // What the user hid on the map stays out of the way there.
        self.map_panel.search.clear();
        self.map_panel.person = None;
        (self.map_panel.only_missing, self.map_panel.only_now) = (true, has_story);
        self.map_panel.want_route(None);
        self.tab = UiTab::Map;
    }

    /// Show what a search finds in the checklist, done or not.
    pub(super) fn list_in_checklist(&mut self, search: String)
    {
        self.completion.search = search;
        self.completion.region = None;
        self.completion.counted_only = false;
        self.completion.filter = ChecklistFilter::All;
        self.completion.grouping = ChecklistGrouping::Category;
        self.tab = UiTab::Completion;
    }

    /// The field in the bar at the top that opens the search, in the middle of
    /// the window where the menus and buttons leave room for it.
    pub(super) fn finder_opener(&mut self, ui: &mut egui::Ui, free: std::ops::Range<f32>)
    {
        let bar = ui.max_rect();
        let middle = ui.ctx().screen_rect().center().x;
        let half = (middle - free.start).min(free.end - middle).min(OPENER_WIDTH / 2.0);
        // Beside the middle there may still be room enough.
        let (left, right) = if half * 2.0 >= LEAST_OPENER { (middle - half, middle + half) } else { (free.start, free.end.min(free.start + OPENER_WIDTH)) };
        if right - left < LEAST_OPENER
        {
            return;
        }
        let area = Rect::from_min_max(pos2(left, bar.center().y - OPENER_HEIGHT / 2.0), pos2(right, bar.center().y + OPENER_HEIGHT / 2.0));
        let response = ui.interact(area, egui::Id::new("finder_opener"), Sense::click());
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Search everything"));
        let colors = colors(ui);
        let near = ui.ctx().animate_bool(response.id, response.hovered() || response.has_focus());
        let fill = theme::mixed(colors.sunken, colors.hovered, near);
        let edge = theme::mixed(colors.line, colors.accent, near * 0.6);
        ui.painter().rect(area, CornerRadius::same(theme::CONTROL_CORNER), fill, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
        Icon::Search.paint(ui.painter(), pos2(area.left() + 17.0, area.center().y), 15.0, colors.muted);
        let cap = key_cap(ui, pos2(area.right() - 7.0, area.center().y), "Ctrl+K");
        let words = |text: &str| return ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(theme::BODY_SIZE), colors.muted);
        let (start, whole) = (area.left() + 32.0, words("Search everything"));
        let line = if start + whole.size().x + 8.0 <= cap.left() { whole } else { words("Search") };
        ui.painter().galley(pos2(start, area.center().y - line.size().y / 2.0), line, colors.muted);
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand).explained(&hints::window::SEARCH_EVERYTHING);
        if response.clicked() && self.can_find()
        {
            self.open_finder();
        }
    }
}

/// Below a kind of which more fit than are shown, a line that lists all of them.
fn with_lists(mut found: Vec<Found>) -> Vec<Found>
{
    for kind in &mut found
    {
        let (icon, place) = match kind.kind
        {
            Kind::Item | Kind::Category => (Icon::Completion, "in the checklist"),
            Kind::Value => (Icon::Edit, "in the save editor"),
            Kind::Mod => (Icon::Library, "in the library"),
            Kind::Files => (Icon::Content, "on the Content page"),
            Kind::Recent | Kind::Page | Kind::Command | Kind::Place | Kind::Profile | Kind::Game | Kind::Explanation => continue,
        };
        if kind.more > 0
        {
            let name = format!("All {} {place}", kind.entries.len().saturating_add(kind.more));
            kind.entries.push(Entry::new((kind.kind, Goal::List(kind.kind)), Sign::Icon(icon), name, ""));
        }
    }
    return found;
}

fn separator(ui: &mut egui::Ui)
{
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0_f32, colors(ui).line));
}

/// One thing that was found.
fn entry_line(ui: &mut egui::Ui, entry: &Entry, search: &str, is_chosen: bool) -> egui::Response
{
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_chosen, &entry.name));
    if !ui.is_rect_visible(row)
    {
        return response;
    }
    let colors = colors(ui);
    let middle = row.center().y;
    let tile = Rect::from_center_size(pos2(row.left() + SIDE + TILE / 2.0, middle), Vec2::splat(TILE));
    match &entry.sign
    {
        Sign::Icon(icon) =>
        {
            ui.painter().rect_filled(tile, CornerRadius::same(theme::CONTROL_CORNER), if is_chosen { colors.surface } else { colors.raised });
            icon.paint(ui.painter(), tile.center(), 15.0, if is_chosen { theme::ink(ui, colors.accent) } else { colors.muted });
        }
        Sign::Category(category) => category.look().paint_tile(ui.painter(), tile),
        Sign::Mod(id) => paint_mod_tile(ui, tile, [id, &entry.name], None, 1.0),
    }
    let mut right = row.right() - SIDE - 4.0;
    let small = egui::FontId::proportional(theme::SMALL_SIZE);
    if !entry.end.is_empty()
    {
        let ink = if entry.is_done { colors.done } else { colors.muted };
        let end = ui.painter().layout_no_wrap(entry.end.clone(), small.clone(), ink);
        right -= end.size().x;
        ui.painter().galley(pos2(right, middle - end.size().y / 2.0), end, ink);
        if entry.is_done
        {
            right -= 16.0;
            Icon::Check.paint(ui.painter(), pos2(right + 6.0, middle), 13.0, ink);
        }
        right -= 14.0;
    }
    let left = tile.right() + 11.0;
    let mut words = name_with_marks(ui, entry, search);
    if !entry.told.is_empty()
    {
        words.append(&entry.told, 11.0, egui::TextFormat { valign: Align::Center, ..egui::TextFormat::simple(small, colors.faint) });
    }
    words.wrap = egui::text::TextWrapping::truncate_at_width((right - left).max(0.0));
    let words = ui.fonts(|fonts| return fonts.layout_job(words));
    ui.painter().galley(pos2(left, middle - words.size().y / 2.0), words, colors.text);
    let said = match &entry.goal
    {
        Goal::Page(tab) => page_hint(*tab).named(&entry.name).keyed(&entry.end),
        Goal::Explained(_, hint) => Said::from(*hint),
        _ => hints::window::FOUND.named(&entry.name).now(&entry.told).keyed("Enter"),
    };
    return response.on_hover_cursor(egui::CursorIcon::PointingHand).explained(said);
}

/// The name, with the letters that were found in another colour.
fn name_with_marks(ui: &egui::Ui, entry: &Entry, search: &str) -> egui::text::LayoutJob
{
    let colors = colors(ui);
    let format = |is_found: bool| {
        let (font, ink) = if is_found
        {
            (theme::strong_font(ui.style(), theme::BODY_SIZE), theme::ink(ui, colors.accent))
        }
        else
        {
            (egui::FontId::proportional(theme::BODY_SIZE), if entry.is_done && entry.kind == Kind::Item { colors.muted } else { colors.text })
        };
        return egui::TextFormat { valign: Align::Center, ..egui::TextFormat::simple(font, ink) };
    };
    let mut job = egui::text::LayoutJob::default();
    let mut part = String::new();
    let mut is_marked = false;
    for (letter, is_found) in entry.name.chars().zip(found_letters(search, &entry.name))
    {
        if is_found != is_marked && !part.is_empty()
        {
            job.append(&std::mem::take(&mut part), 0.0, format(is_marked));
        }
        is_marked = is_found;
        part.push(letter);
    }
    job.append(&part, 0.0, format(is_marked));
    return job;
}

/// The keys at the foot of the search.
fn foot(ui: &mut egui::Ui)
{
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), FOOT_HEIGHT), Sense::hover());
    let colors = colors(ui);
    let mut right = area.right() - SIDE;
    for (key, what) in [("Esc", "closes"), ("Shift+Enter", "shows it in the checklist"), ("Enter", "opens"), ("\u{2191} \u{2193}", "choose")]
    {
        let font = egui::FontId::proportional(theme::TINY_SIZE + 0.5);
        let text = ui.painter().layout_no_wrap(what.to_string(), font, colors.faint);
        right -= text.size().x;
        if right < area.left() + SIDE + 70.0
        {
            return;
        }
        ui.painter().galley(pos2(right, area.center().y - text.size().y / 2.0), text, colors.faint);
        right = key_cap(ui, pos2(right - 6.0, area.center().y), key).left() - 16.0;
    }
}

/// The name of a key on a small plate that ends at `right`.
pub(super) fn key_cap(ui: &egui::Ui, right: egui::Pos2, key: &str) -> Rect
{
    let colors = colors(ui);
    let text = ui.painter().layout_no_wrap(key.to_string(), theme::strong_font(ui.style(), theme::TINY_SIZE), colors.muted);
    let size = vec2(text.size().x + 12.0, 19.0);
    let plate = Rect::from_min_size(pos2(right.x - size.x, right.y - size.y / 2.0), size);
    ui.painter().rect(plate, CornerRadius::same(5), colors.raised, Stroke::new(1.0_f32, colors.line), egui::StrokeKind::Inside);
    let place = Align2::CENTER_CENTER.anchor_size(plate.center(), text.size());
    ui.painter().galley(place.min, text, colors.muted);
    return plate;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_keys_go_round_the_lines()
    {
        let down = |down: usize| return Pressed { down, ..Pressed::default() };
        let up = Pressed { up: 1, ..Pressed::default() };
        assert_eq!([down(1).chosen(0, 3), down(1).chosen(2, 3), up.chosen(0, 3), up.chosen(2, 3)], [1, 0, 2, 1]);
        assert_eq!(down(0).chosen(7, 3), 2, "a shorter list keeps a line chosen");
        assert_eq!(down(1).chosen(4, 0), 0);
    }

    #[test]
    fn the_chosen_line_stays_chosen_when_what_was_read_meanwhile_moves_it()
    {
        let [ganton, trees, money] = [Goal::Mod("ganton".to_string()), Goal::Mod("trees".to_string()), Goal::Value("money".to_string())];
        let key = trees.key();
        assert_eq!(line_of(&[&ganton, &trees], 1, Some(&key)), 1);
        assert_eq!(line_of(&[&money, &ganton, &trees], 1, Some(&key)), 2, "a line came in above it");
        assert_eq!(line_of(&[&trees, &ganton, &trees], 2, Some(&key)), 2, "what was opened before is there twice");
        assert_eq!(line_of(&[&money, &ganton], 1, Some(&key)), 1, "it is gone");
        assert_eq!(line_of(&[&money, &trees], 0, None), 0, "without a choice the first line stays the first");
    }

    #[test]
    fn a_district_opens_on_the_map_or_in_the_checklist()
    {
        let mut window = ManagerWindow::new(crate::test_support::test_fixture_root("finder-place"), crate::preferences::UiPreferences::default());
        let context = egui::Context::default();
        let place = |name: &str, is_region: bool| return Goal::Place { name: name.to_string(), is_region };
        window.follow_goal(&context, place("Los Santos", true), false);
        assert_eq!((window.tab, window.map_panel.region.as_deref()), (UiTab::Map, Some("Los Santos")));
        window.follow_goal(&context, place("Ganton", false), false);
        assert_eq!((window.tab, window.map_panel.region.as_deref()), (UiTab::Map, None));
        window.follow_goal(&context, Goal::Mod("trees".to_string()), false);
        window.follow_goal(&context, place("Ganton", false), true);
        assert!(window.tab == UiTab::Completion && window.completion.filter == ChecklistFilter::All);
        assert_eq!(window.completion.search, "Ganton");
        assert_eq!(window.finder.recent, ["place:Ganton", "mod:trees", "place:Los Santos"], "each only once, the last one first");
        window.open_finder();
        assert_eq!(window.finder.recent.len(), 3, "it is remembered while the window is open");
    }

    #[test]
    fn typing_and_enter_open_a_page()
    {
        let mut window = ManagerWindow::new(crate::test_support::test_fixture_root("finder"), crate::preferences::UiPreferences::default());
        window.open_finder();
        let context = egui::Context::default();
        let screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 800.0)));
        let enter = egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        for events in [vec![], vec![], vec![egui::Event::Text("telem".to_string())], vec![], vec![enter]]
        {
            let input = egui::RawInput { screen_rect, events, ..egui::RawInput::default() };
            let _ = context.run(input, |context| window.finder(context));
        }
        assert!(!window.finder.is_open && window.tab == UiTab::Telemetry);
    }
}
