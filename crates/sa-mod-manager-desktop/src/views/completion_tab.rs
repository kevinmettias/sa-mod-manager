//! The Completion tab: how far the save is and where it stands in the story at
//! the left, and beside it the checklist, a card for each group of items. A wide
//! window has what to do next at the right.

use eframe::egui::{self, Margin, Rect, UiBuilder, vec2};
use std::collections::BTreeSet;
use self::last_card::{Column, LastCard};
use self::card_sections::{CardHead, NearestItem, Together, by_opening, card_sections, put_in_order};
use self::controls::{ControlClick, Foldable, Offered, ViewSettings, controls};
pub(super) use self::group_cards::goal_star;
pub(super) use self::time_left::TimeLeft;
use self::districts::{FEW_DISTRICTS, RegionLineClick, by_region, region_line};
use self::group_cards::{CardClick, CardFigure, CardState, GroupSign, KindLeft, card_columns, group_card};
use self::bunch::{ListRow, bunched};
use self::item_cell::{ItemCell, Marking, is_found_by_a_heading};
use self::kept_lists::{Wishes, kept_counts, kept_groups, kept_regions};
use self::list_head::{HeadOf, ListHead};
use self::list_map::{GAP, LEAST_HEIGHT, ListBeside, ListMaps, MapClick, with_spare_room};
use self::listing::{ItemGroup, Kind, ListedItem, ListingRequest, MapPart, NO_PLACE};
use self::next_card::{Narrowed, nearest_of_each_kind, next_card};
use self::item_table::shared_beginnings;
use self::named_list::NamedList;
use self::number_board::NumberBoard;
use self::numbered::on_the_board;
use self::route_card::PlannedWay;
pub(crate) use self::route_wish::open_route_menu;
use self::route_wish::RouteWish;
use self::opened_list::bring_into_view;
use self::region_table::{RegionClick, WantedList, fits_a_table, region_head, region_table};
use self::sections::{Section, SectionHead, When, sections_by_distance, sections_of, soonest_first, waits_for};
use self::shared_facts::shared_facts;
use super::super::state::UiTab;
use super::super::theme;
use super::super::window::{CardOrder, Checklist, ChecklistFilter, ChecklistGrouping, GameIcon, HistoryPanelState, ManagerWindow, MarkWish, MarkerKey, SincePanelState, Wish};
use super::cards::{CARD_GAP, card_frame};
use super::compact_text::distance_in_words;
use super::hint::{Explained, Said};
use super::hints;
use super::icons::{Icon, Weight, labeled_button};
use super::map_view::land_around::{LEAST_LAND, LandCard};
use super::map_view::rows_in_sight::RowsInSight;
use super::page_outline::come_out_of_outline;
use super::page_parts::{counted, thousands};
use super::save_editor::WantedItem;
use super::save_picker::PickerStatus;
use super::scroll_fade::{FadedEnds, show_faded, show_faded_at};
use super::state_marks::CategoryLook;
use crate::capabilities::world_map::MarkerState;
use crate::capabilities::world_map::regions::ELSEWHERE;
use crate::workspace::{SaveHistory, SessionProgress};

mod beside_game;
mod bunch;
mod card_sections;
mod controls;
mod districts;
mod export;
mod gain_bar;
mod group_cards;
mod history_chart;
mod item_cell;
mod item_row;
mod item_table;
mod kept_lists;
pub(crate) use self::kept_lists::KeptLists;
mod last_card;
mod list_head;
mod list_map;
mod list_outline;
mod listing;
mod named_list;
mod next_card;
mod number_board;
mod numbered;
mod opened_list;
mod region_table;
mod route_card;
mod route_wish;
mod sections;
mod since;
mod skills_card;
pub(super) mod session_list;
mod shared_facts;
mod story_card;
mod story_road;
mod summary;
pub(super) use self::summary::{Headline, item_totals};
mod time_left;

use self::list_outline::{checklist_outline, next_outline};

/// From this width on, the figures stand beside the checklist.
const SIDE_BY_SIDE: f32 = 800.0;
const FIGURES_WIDTH: f32 = 350.0;

/// The figures leave a narrow page as much for the checklist.
const FIGURES_SHARE: f32 = 0.35;

/// From this width on, there is room at both sides of the checklist.
const BOTH_SIDES: f32 = 1660.0;
const NEXT_WIDTH: f32 = 390.0;

/// How many kinds of things to do next are listed: in a column of their own, and
/// above the story, which is to stay in sight.
const MOST_KINDS: usize = 9;
const FEW_KINDS: usize = 5;

/// The same on a narrow page, such as beside the game, where the list is below them.
const KINDS_ABOVE_THE_LIST: usize = 3;

/// What stands beside the checklist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PageShape
{
    /// Nothing: the figures stand above it, and the cards below.
    Stacked,
    /// The figures, with what to do next among them.
    OneSide,
    /// The figures at the left and what to do next at the right.
    TwoSides,
}

impl PageShape
{
    fn of(width: f32) -> Self
    {
        return match width
        {
            width if width >= BOTH_SIDES => Self::TwoSides,
            width if width >= SIDE_BY_SIDE => Self::OneSide,
            _ => Self::Stacked,
        };
    }
}

/// A map under a list that ends long before the page does.
struct LandBelow
{
    room: Rect,
    places: Vec<MarkerKey>,
}

impl LandBelow
{
    /// Nothing where the list leaves too little room, or `places` names nothing.
    fn of<Drawn>(list: &egui::scroll_area::ScrollAreaOutput<Drawn>, places: impl FnOnce() -> Vec<MarkerKey>) -> Option<Self>
    {
        let mut room = list.inner_rect;
        room.min.y += list.content_size.y + CARD_GAP;
        if room.height() < LEAST_LAND
        {
            return None;
        }
        let places = places();
        return (!places.is_empty()).then_some(Self { room, places });
    }
}

/// The map with what a list names: a district, what somebody gives, or else its categories.
fn map_of(group: &ItemGroup) -> ChecklistAction
{
    if let Some(part) = group.on_the_map()
    {
        return ChecklistAction::ShowPartOnMap(part);
    }
    let with_place = group.items.iter().filter(|item| return item.place.is_some());
    let categories: BTreeSet<String> = with_place.map(|item| return item.category_id.clone()).collect();
    return ChecklistAction::ShowCategoriesOnMap(categories.into_iter().collect());
}

/// The places of what is listed, for a map to mark; none for what has no known one.
fn places_listed(groups: &[ItemGroup]) -> Vec<MarkerKey>
{
    let items = groups.iter().flat_map(|group| return &group.items);
    return items.filter(|item| return item.place.is_some()).map(ListedItem::key).collect();
}

/// How the items of an open list stand.
enum Shown<'c>
{
    /// By their numbers, on a board.
    Numbers(NumberBoard, Vec<ItemCell<'c>>),
    /// By their names, under headings that say when they can be done.
    Names(NamedList<'c>),
}

/// What was asked for, as far as it decides how the groups are shown.
#[derive(Clone, Copy)]
struct Asked
{
    filter: ChecklistFilter,
    is_searching: bool,
    /// How many items the search finds, whether the filter lists them or not.
    found: usize,
    /// One list by the distance, and what has no place below it.
    is_by_distance: bool,
}

impl Asked
{
    /// Whether the groups without any of it are hidden. Under "To do" they stay:
    /// what is complete there is worth seeing.
    fn is_picked(&self) -> bool
    {
        return self.is_searching || self.filter.is_told_by_the_story() || self.filter == ChecklistFilter::Done;
    }

    /// Whether what is picked is a handful, which is listed at once.
    fn is_handful(&self) -> bool
    {
        return self.is_searching || matches!(self.filter, ChecklistFilter::Ending | ChecklistFilter::Missed);
    }

    /// Whether the group has something of it, or something to say about it.
    fn shows(&self, group: &ItemGroup) -> bool
    {
        return !self.is_picked() || !group.items.is_empty() || (self.is_searching && group.note.is_some());
    }

    /// Whether so many groups have cards that open and close them. Where all the
    /// lists are open anyway, cards would say the same twice, and count what is
    /// not listed.
    fn has_cards(&self, groups: usize) -> bool
    {
        return groups > 1 && !self.is_handful() && !self.is_by_distance;
    }
}

/// What the user clicked in the checklist, applied after it is drawn.
enum ChecklistAction
{
    Toggle(String),
    /// Show the regions that are folded away, or else what is in each group.
    OpenMore { groups: Vec<String>, regions: Vec<String> },
    /// Close each group, or else fold the regions away.
    CloseMore { groups: Vec<String>, regions: Vec<String> },
    /// Fold the districts of a region away, or show them again.
    TurnRegion(String),
    /// Whether the lists begin with what lies nearest.
    NearestFirst(bool),
    /// Whether what only has a number stands on a board, or below each other by name.
    ByNumber(bool),
    ShowOnMap { category: String, item: String },
    /// Show what it looks like where the item is.
    Visit { category: String, item: String },
    /// Open the save editor on the item's record.
    Edit { category: String, item: String },
    /// Keep the user's own mark for an item the save says nothing about.
    /// The user's own mark on what the save does not record; `None` takes it away.
    Mark { category: String, item: String, done: Option<bool> },
    /// Ask for an item to be `done` in the save.
    Want { category: String, item: String, done: bool, is_done: bool },
    /// The same for several items at once.
    WantAll { items: Vec<ItemToMark>, done: bool },
    /// List only these items, by category.
    List(ChecklistFilter),
    /// List what is searched for whatever has become of it.
    ListEveryHit,
    /// List a category of a region.
    ListRegion(WantedList),
    /// Open the map on this region alone.
    ShowRegionOnMap(String),
    /// Mark what changed since the save before on the map.
    ShowChangesOnMap,
    /// Mark what the time of playing brought whose first save was written then.
    ShowSessionOnMap(u64),
    /// Plan a route through the shops that have something of this category.
    PlanShopping(String),
    /// Open the map on these categories alone, with the filter and the region of the list.
    ShowCategoriesOnMap(Vec<String>),
    /// Go for this category, or no longer.
    Goal(String),
    /// Open the map on this part of the game, with the filter of the list.
    ShowPartOnMap(MapPart),
    /// The pointer is on this item: a map on the page shows where it is.
    Point(MarkerKey),
    /// List what can be done now by its distance.
    ListNearest,
    /// List the missions in playing order, from the one that can be played.
    ListMissions,
    /// Open the map with a way through these places.
    PlanRoute(RouteWish),
    /// Go on to the next stop of the route, or back to the one before.
    StepRoute(bool),
    /// Lead the route through what fits into so many minutes, or through all of it.
    TakeTime(Option<u16>),
    EndRoute,
}

/// The link that opens an item on the map.
pub(super) fn map_link(checklist: &Checklist, category: &str, item: &str) -> String
{
    let package = checklist.report.package.as_ref().map(|package| return package.id.as_str());
    return format!("{}:{category}:{item}", package.unwrap_or_default());
}

/// An item that is to be marked, and how the save has it.
struct ItemToMark
{
    category: String,
    item: String,
    is_done: bool,
}

impl ManagerWindow
{
    /// Whether there is a list of what to do next, or will be when the save is
    /// read.
    pub(super) fn knows_what_is_next(&self) -> bool
    {
        let checklist = self.completion.checklist.as_ref();
        return checklist.map_or(self.completion.is_loading(), |checklist| return !checklist.players.is_empty() || !checklist.places.is_empty());
    }

    /// What to do next in the game, for another page.
    pub(super) fn next_up(&mut self, ui: &mut egui::Ui, most: usize)
    {
        let Some(checklist) = self.completion.checklist.take() else
        {
            next_outline(ui, most);
            return;
        };
        let everywhere = Narrowed {
            counted_only: false,
            region: None,
            character: None,
            goals: &self.completion.goals,
            way: PlannedWay::of(&self.map_panel),
        };
        match next_card(ui, &checklist, everywhere, most)
        {
            Some(ChecklistAction::ListNearest) =>
            {
                (self.completion.region, self.completion.character) = (None, None);
                self.completion.counted_only = false;
                self.list_nearest();
                self.tab = UiTab::Completion;
            }
            Some(ChecklistAction::List(filter)) =>
            {
                self.list_only(filter);
                self.completion.character = None;
                self.tab = UiTab::Completion;
            }
            Some(ChecklistAction::ListRegion(wanted)) =>
            {
                self.list_region(wanted);
                self.completion.character = None;
                self.tab = UiTab::Completion;
            }
            Some(ChecklistAction::PlanRoute(wish)) =>
            {
                self.completion.checklist = Some(checklist);
                self.plan_wished_route(wish, None, None);
                self.tab = UiTab::Map;
                return;
            }
            Some(ChecklistAction::StepRoute(forward)) => self.step_route(forward),
            Some(ChecklistAction::TakeTime(minutes)) => self.take_route_time(minutes),
            Some(ChecklistAction::EndRoute) => self.end_route(),
            Some(ChecklistAction::ShowOnMap { category, item }) => self.open_map_marker(map_link(&checklist, &category, &item)),
            Some(ChecklistAction::Visit { category, item }) => self.visit_map_marker(map_link(&checklist, &category, &item)),
            Some(ChecklistAction::Point(marker)) => self.map_panel.pointed = Some(marker),
            _ => {}
        }
        self.completion.checklist = Some(checklist);
    }

    /// What that list names, for a map to mark.
    pub(super) fn nearest_to_do(&self, most: usize) -> Vec<MarkerKey>
    {
        let everywhere = Narrowed { counted_only: false, region: None, character: None, goals: &self.completion.goals, way: None };
        let checklist = self.completion.checklist.as_ref();
        return checklist.map(|checklist| return nearest_of_each_kind(checklist, everywhere, most)).unwrap_or_default();
    }

    /// List by category what this filter lets through. What says so counts everything, so
    /// nothing else may hide a part of it.
    fn list_only(&mut self, filter: ChecklistFilter)
    {
        (self.completion.filter, self.completion.grouping) = (filter, ChecklistGrouping::Category);
        self.completion.counted_only = false;
        self.completion.region = None;
        self.completion.search.clear();
    }

    fn list_region(&mut self, WantedList { region, category }: WantedList)
    {
        self.completion.region = region;
        self.completion.grouping = ChecklistGrouping::Category;
        self.completion.search.clear();
        self.completion.just_opened.clone_from(&category);
        self.completion.expanded.extend(category);
    }

    fn list_nearest(&mut self)
    {
        self.completion.grouping = ChecklistGrouping::Nearest;
        self.completion.filter = ChecklistFilter::Now;
        self.completion.search.clear();
    }

    fn list_missions(&mut self)
    {
        self.completion.list_all_of(ChecklistFilter::ToDo, ChecklistGrouping::Story);
        self.completion.just_opened = Some(self::story_road::NEXT_MISSION.to_string());
    }

    pub(crate) fn completion_panel(&mut self, ui: &mut egui::Ui)
    {
        if self.package_notice(ui)
        {
            return;
        }
        let install_root = self.game_root();
        // The lists say anew what the pointer is on.
        self.map_panel.pointed = None;
        self.completion.follow(ui.ctx(), &self.save_source, &install_root);
        let sessions = self.play_sessions();
        self.map_panel.take_pace(crate::workspace::seconds_for_one(&sessions));
        let shown = self.completion.checklist.as_ref().map(|checklist| return checklist.save.clone());
        let beside = self.completion.checklist.as_ref().and_then(|checklist| return checklist.beside);
        kept_in_width(ui, |ui| {
            self.save_picker(ui, &PickerStatus {
                shown: shown.as_ref(),
                beside,
                is_loading: self.completion.is_loading(),
                reading: Some("Reading the save..."),
            });
            self.save_marks_bar(ui);
        });
        // The lists that are open have a map beside them.
        if !self.completion.expanded.is_empty() || self.completion.grouping == ChecklistGrouping::Nearest
        {
            self.follow_map(ui.ctx());
        }
        ui.add_space(4.0);
        if let Some(error) = self.completion.error.clone()
        {
            let is_shown = self.completion.checklist.is_some();
            self.page_failure(ui, "The checklist cannot be shown", &error, is_shown);
        }
        let page = ui.available_rect_before_wrap();
        let Some(checklist) = &self.completion.checklist else
        {
            if self.completion.is_loading()
            {
                checklist_outline(ui);
            }
            return;
        };
        let history = self.save_panel.history.as_ref();
        let past = Past { history, sessions: &sessions };
        let regions_told = kept_regions(checklist, self.completion.counted_only && checklist.data.progress.tells_needed());
        let by_region = regions_told.told();
        let tallies = &by_region.tallies;
        let regions = tallies.regions().into_iter().map(|region| return (region, tallies.region(region))).collect();
        let offered = Offered::by(checklist, regions, self.completion.is_placing());
        let grouping = offered.grouping_to_show(self.completion.grouping);
        let search = self.completion.search.trim().to_lowercase();
        let counted_only = self.completion.counted_only && offered.tells_needed;
        let filter = self.completion.filter.where_told(offered.has_story);
        // A region of another game, or one whose places are still being read.
        let wanted_region = self.completion.region.clone();
        let region = offered.regions.iter().find(|(name, _)| return Some(*name) == wanted_region.as_deref()).copied();
        let grouping = grouping.filter(|_| return region.is_some() || wanted_region.is_none() || !offered.is_placing);
        // One of another game counts for nobody.
        let wanted_character = self.completion.character.clone();
        let character = offered.characters.iter().map(|(name, _)| return *name).find(|name| return Some(*name) == wanted_character.as_deref());
        let request = |grouping: ChecklistGrouping| {
            let region = region.map(|(name, _)| return name).filter(|_| return grouping != ChecklistGrouping::Region);
            return ListingRequest { grouping, filter, counted_only, region, character, search: &search };
        };
        let counts = kept_counts(checklist, &request(grouping.unwrap_or_default()));
        let wishes = Wishes { goals: self.completion.goals.clone(), nearest_first: self.completion.nearest_first };
        let listed = grouping.map(|grouping| return (grouping, kept_groups(checklist, &request(grouping), wishes)));
        let asked = Asked {
            filter,
            is_searching: !search.is_empty(),
            found: counts.of(ChecklistFilter::All),
            is_by_distance: grouping == Some(ChecklistGrouping::Nearest),
        };
        let is_table = |grouping: &ChecklistGrouping| {
            return *grouping == ChecklistGrouping::Region && !asked.is_searching && fits_a_table(offered.regions.len());
        };
        // The way through the story tells what is left. One region or character has no way of its own.
        let is_road = |grouping: &ChecklistGrouping| {
            let tells_all = matches!(filter, ChecklistFilter::ToDo | ChecklistFilter::All) && region.is_none() && character.is_none();
            return *grouping == ChecklistGrouping::Story && tells_all && !asked.is_searching && offered.has_story;
        };
        let has_table = listed.as_ref().is_some_and(|(grouping, _)| return is_table(grouping));
        let shown_groups = listed.as_ref().map_or(0, |(_, groups)| return groups.iter().filter(|group| return asked.shows(group)).count());
        let has_cards = !has_table && asked.has_cards(shown_groups);
        // Of one region alone, the line above says it all.
        let stands_by_region = has_cards && grouping == Some(ChecklistGrouping::Area) && offered.has_wide_regions && region.is_none();
        let regions = (stands_by_region && shown_groups > FEW_DISTRICTS).then(|| return tallies.regions().into_iter().filter(|region| return *region != NO_PLACE).collect::<Vec<_>>());
        let mut action = None;
        // The list borrows the whole panel, so these are out of it meanwhile.
        let mut since = std::mem::take(&mut self.completion.since);
        let mut chart = std::mem::take(&mut self.completion.history);
        let mut textures = std::mem::take(&mut self.map_panel.textures);
        let shape = PageShape::of(ui.available_width());
        let narrowed = Narrowed {
            counted_only,
            region: region.map(|(name, _)| return name),
            character,
            goals: &self.completion.goals,
            way: PlannedWay::of(&self.map_panel),
        };
        // The chart is the last card of the column that leaves it room.
        let mut last = LastCard::of(ui, &checklist.save);
        if shape != PageShape::Stacked
        {
            let frame = egui::Frame::new().inner_margin(Margin { left: 0, right: 14, top: 0, bottom: 0 });
            let side = egui::SidePanel::left("completion_figures").frame(frame).resizable(false).show_separator_line(false);
            let width = FIGURES_WIDTH.min(ui.available_width() * FIGURES_SHARE);
            side.exact_width(width).show_inside(ui, |ui| {
                show_faded(ui, egui::ScrollArea::vertical().id_salt("completion_figures_scroll").auto_shrink([false, false]), |ui| {
                    action = figures(ui, checklist, (shape, narrowed), past, &mut since);
                    let mut draw = |ui: &mut egui::Ui| chart_card(ui, checklist, shape, history, (&mut since, &mut chart));
                    match shape
                    {
                        PageShape::TwoSides => last.show_in(ui, Column::Figures, draw),
                        PageShape::OneSide | PageShape::Stacked => draw(ui),
                    }
                });
            });
        }
        if shape == PageShape::TwoSides
        {
            let frame = egui::Frame::new().inner_margin(Margin { left: 14, right: 0, top: 0, bottom: 0 });
            let side = egui::SidePanel::right("completion_next").frame(frame).resizable(false).show_separator_line(false);
            side.exact_width(NEXT_WIDTH).show_inside(ui, |ui| {
                show_faded(ui, egui::ScrollArea::vertical().id_salt("completion_next_scroll").auto_shrink([false, false]), |ui| {
                    ui.spacing_mut().item_spacing.y = CARD_GAP;
                    action = next_card(ui, checklist, narrowed, MOST_KINDS).or(action.take());
                    self::skills_card::skills_card(ui, checklist);
                    last.show_in(ui, Column::Next, |ui| chart_card(ui, checklist, shape, history, (&mut since, &mut chart)));
                });
            });
            last.keep(ui);
        }
        let settings = ViewSettings {
            search: &mut self.completion.search,
            filter: &mut self.completion.filter,
            grouping: &mut self.completion.grouping,
            order: &mut self.completion.order,
            counted_only: &mut self.completion.counted_only,
            region: &mut self.completion.region,
            character: &mut self.completion.character,
        };
        let foldable = match (has_cards, regions.is_some())
        {
            (false, _) => Foldable::Nothing,
            (true, false) => Foldable::Groups,
            (true, true) => Foldable::GroupsAndRegions,
        };
        let mut maps = ListMaps::new(&self.map_panel, &mut textures);
        let clicked = controls(ui, settings, &offered, &counts, foldable);
        ui.add_space(4.0);
        let area = egui::ScrollArea::vertical().id_salt("completion_scroll").auto_shrink([false, false]);
        let list = show_faded_at(ui, area, if has_table { FadedEnds::Lower } else { FadedEnds::Both }, |ui| {
            // What is searched for comes first.
            if shape == PageShape::Stacked && !asked.is_searching
            {
                action = self::summary::summary(ui, checklist, past.sessions, &since).map(ChecklistAction::ListRegion);
                ui.add_space(CARD_GAP);
                action = next_card(ui, checklist, narrowed, KINDS_ABOVE_THE_LIST).or(action.take());
                ui.add_space(CARD_GAP);
            }
            match &listed
            {
                Some((grouping, _)) if is_table(grouping) =>
                {
                    action = region_table(ui, checklist, &by_region, filter).map(ChecklistAction::ListRegion).or(action.take());
                }
                Some((grouping, listed)) if is_road(grouping) =>
                {
                    action = self.story_road(ui, checklist, listed, &mut maps).or(action.take());
                }
                Some((grouping, listed)) =>
                {
                    if let Some((name, tally)) = region.filter(|_| return *grouping != ChecklistGrouping::Region)
                    {
                        action = match region_head(ui, name, tally)
                        {
                            Some(RegionClick::ShowOnMap) => Some(ChecklistAction::ShowRegionOnMap(name.to_string())),
                            Some(RegionClick::Leave) => Some(ChecklistAction::ListRegion(WantedList { region: None, category: None })),
                            None => action.take(),
                        };
                        ui.add_space(4.0);
                    }
                    action = self.checklist_groups(ui, checklist, listed, (asked, regions.as_deref()), &mut maps).or(action.take());
                }
                None =>
                {
                    ui.horizontal(|ui| {
                        let turning = ui.spinner();
                        let words = ui.weak("Reading from the game's files where the items are...");
                        turning.union(words).explained(&hints::completion::PLACING);
                });
                    }
                }
                if shape == PageShape::Stacked && !asked.is_searching
                {
                    ui.add_space(CARD_GAP);
                    ui.spacing_mut().item_spacing.y = CARD_GAP;
                    action = cards(ui, checklist, (shape, narrowed), past, &mut since).or(action.take());
                    chart_card(ui, checklist, shape, history, (&mut since, &mut chart));
                }
            });
        (self.completion.since, self.completion.history) = (since, chart);
        let maps = maps.finish();
        if self.completion.lit_place != maps.pointed
        {
            self.completion.lit_place = maps.pointed;
            ui.ctx().request_repaint();
        }
        // The map shows what stands above it: the handful that is listed, or else what is next.
        let has_handful = asked.is_handful() && !has_table;
        let below = LandBelow::of(&list, || {
            return match &listed
            {
                // One map says enough.
                _ if maps.has_any => Vec::new(),
                Some((_, groups)) if has_handful => places_listed(groups),
                _ => nearest_of_each_kind(checklist, narrowed, MOST_KINDS),
            };
        });
        self.map_panel.textures = textures;
        let title = self.title_of_way().or(has_handful.then_some("Where they are"));
        // The card of the route gives way to what is searched for on a narrow page.
        let has_stops_beside = shape != PageShape::Stacked || !asked.is_searching;
        // It is in view now, unless the places are still being read.
        if listed.is_some()
        {
            self.completion.just_opened = None;
        }
        let region_names: Vec<String> = match &regions
        {
            Some(regions) => regions.iter().copied().chain([ELSEWHERE]).map(str::to_string).collect(),
            None => Vec::new(),
        };
        let action = match (clicked, &listed)
        {
            (Some(ControlClick::OpenAll), Some((_, listed))) =>
            {
                Some(ChecklistAction::OpenMore { groups: keys_of(listed), regions: region_names })
            }
            (Some(ControlClick::CloseAll), listed) =>
            {
                let groups = listed.as_ref().map(|(_, listed)| return keys_of(listed)).unwrap_or_default();
                Some(ChecklistAction::CloseMore { groups, regions: region_names })
            }
            (Some(ControlClick::Export), Some((grouping, listed))) =>
            {
                let exported = self::export::exported_list(&self.completion, *grouping, checklist, listed);
                self.export_checklist(&exported);
                self.land_below_the_list(ui, title, has_stops_beside, below);
                return;
            }
            (Some(ControlClick::OpenAll | ControlClick::Export), None) | (None, _) => action,
        };
        match action
        {
            None => {}
            Some(ChecklistAction::Toggle(category)) =>
            {
                if !self.completion.expanded.remove(&category)
                {
                    self.completion.expanded.insert(category.clone());
                    self.completion.just_opened = Some(category);
                }
            }
            Some(ChecklistAction::OpenMore { groups, regions }) => self.completion.open_more(groups, &regions),
            Some(ChecklistAction::CloseMore { groups, regions }) => self.completion.close_more(&groups, regions),
            Some(ChecklistAction::TurnRegion(region)) => self.completion.turn_region(region),
            Some(ChecklistAction::List(filter)) => self.list_only(filter),
            Some(ChecklistAction::NearestFirst(is_first)) => self.completion.nearest_first = is_first,
            Some(ChecklistAction::ByNumber(is_board)) => self.completion.numbers_listed = !is_board,
            Some(ChecklistAction::ListEveryHit) => self.completion.filter = ChecklistFilter::All,
            Some(ChecklistAction::ListRegion(wanted)) => self.list_region(wanted),
            Some(ChecklistAction::ShowChangesOnMap) =>
            {
                self.map_panel.changes_wanted = true;
                self.tab = UiTab::Map;
            }
            Some(ChecklistAction::ShowSessionOnMap(first_unix)) =>
            {
                self.map_panel.open_session(first_unix);
                self.tab = UiTab::Map;
            }
            Some(ChecklistAction::ShowRegionOnMap(region)) =>
            {
                self.map_panel.clear_filters();
                self.map_panel.region = Some(region);
                self.map_panel.character.clone_from(&self.completion.character);
                self.map_panel.fit_wanted = true;
                self.tab = UiTab::Map;
            }
            Some(ChecklistAction::Goal(category)) => self.completion.turn_goal(category),
            Some(ChecklistAction::ShowCategoriesOnMap(categories)) =>
            {
                let filter = self.completion.filter.where_told(checklist.report.story.is_some());
                let (only_missing, only_now) = on_the_map(filter);
                self.map_panel.show_alone(categories, only_missing);
                self.map_panel.only_now = only_now;
                self.map_panel.region.clone_from(&self.completion.region);
                self.map_panel.character.clone_from(&self.completion.character);
                self.tab = UiTab::Map;
            }
            Some(ChecklistAction::ShowPartOnMap(part)) =>
            {
                self.map_panel.clear_filters();
                let filter = self.completion.filter.where_told(checklist.report.story.is_some());
                (self.map_panel.only_missing, self.map_panel.only_now) = on_the_map(filter);
                self.map_panel.region.clone_from(&self.completion.region);
                self.map_panel.character.clone_from(&self.completion.character);
                self.map_panel.fit_wanted = matches!(part, MapPart::Person(_));
                match part
                {
                    MapPart::District(name) => self.map_panel.go_to_district(name),
                    MapPart::Person(name) => self.map_panel.person = Some(name),
                }
                self.tab = UiTab::Map;
            }
            Some(ChecklistAction::Point(marker)) => self.map_panel.pointed = Some(marker),
            Some(ChecklistAction::ListNearest) => self.list_nearest(),
            Some(ChecklistAction::ListMissions) => self.list_missions(),
            Some(ChecklistAction::PlanRoute(wish)) =>
            {
                self.plan_wished_route(wish, self.completion.region.clone(), self.completion.character.clone());
                self.tab = UiTab::Map;
            }
            Some(ChecklistAction::PlanShopping(category)) =>
            {
                self.map_panel.show_alone(vec![category.clone()], true);
                self.map_panel.want_shopping(vec![category]);
                self.tab = UiTab::Map;
            }
            Some(ChecklistAction::StepRoute(forward)) => self.step_route(forward),
            Some(ChecklistAction::TakeTime(minutes)) => self.take_route_time(minutes),
            Some(ChecklistAction::EndRoute) => self.end_route(),
            Some(ChecklistAction::ShowOnMap { category, item }) => self.open_map_marker(map_link(checklist, &category, &item)),
            Some(ChecklistAction::Visit { category, item }) => self.visit_map_marker(map_link(checklist, &category, &item)),
            Some(ChecklistAction::Edit { category, item }) =>
            {
                let save = checklist.save.clone();
                self.open_save_editor_at(&save.place, &save.path, &WantedItem { category: &category, id: &item });
            }
            Some(ChecklistAction::Mark { category, item, done }) =>
            {
                if let Err(reason) = self.completion.mark(&category, &item, done)
                {
                    self.last_error = Some(reason);
                }
                self.map_panel.marks_changed();
            }
            Some(ChecklistAction::Want { category, item, done, is_done }) =>
            {
                let save = checklist.save.clone();
                self.stage_mark(&save, &category, &item, Wish { done, is_done });
            }
            Some(ChecklistAction::WantAll { items, done }) =>
            {
                let marks = items.into_iter().map(|ItemToMark { category, item, is_done }| {
                    return MarkWish { category, item, wish: Wish { done, is_done } };
                });
                let (save, marks) = (checklist.save.clone(), marks.collect());
                self.stage_marks(&save, marks);
            }
        }
        self.land_below_the_list(ui, title, has_stops_beside, below);
        come_out_of_outline(ui, list_outline::PAGE, (page, 0), theme::colors(ui).window);
    }

    /// The map in the room that the list leaves.
    fn land_below_the_list(&mut self, ui: &mut egui::Ui, title: Option<&str>, has_stops_beside: bool, below: Option<LandBelow>)
    {
        if let Some(LandBelow { room, places }) = below
        {
            let land = LandCard { room: room.height(), title, places: &places, has_stops_beside };
            ui.allocate_new_ui(UiBuilder::new().max_rect(room), |ui| self.land_around(ui, land));
        }
    }

    /// The groups: their cards with the lists of the open ones, or the lists alone.
    /// Districts stand by their regions, where those are given.
    fn checklist_groups(
        &self,
        ui: &mut egui::Ui,
        checklist: &Checklist,
        groups: &[ItemGroup],
        (asked, regions): (Asked, Option<&[&str]>),
        maps: &mut ListMaps<'_>,
    ) -> Option<ChecklistAction>
    {
        let mut action = None;
        let Asked { filter, is_searching, found, .. } = asked;
        let mut shown: Vec<&ItemGroup> = groups.iter().filter(|group| return asked.shows(group)).collect();
        if shown.is_empty() && asked.is_picked()
        {
            let words = if is_searching { nothing_found(filter, found) } else { nothing_listed(filter).to_string() };
            ui.weak(words).explained(&hints::completion::NOTHING_LISTED);
            let hint = &hints::completion::SHOW_FOUND;
            if is_searching && found > 0 && labeled_button(ui, Icon::Search, hint.name, Weight::Plain).explained(hint).clicked()
            {
                action = Some(ChecklistAction::ListEveryHit);
            }
        }
        if !asked.has_cards(shown.len())
        {
            // A handful has its map below, for all of its lists.
            let beside = (!asked.is_handful()).then_some(maps);
            return self.lists_alone(ui, checklist, &shown, beside).or(action);
        }
        let (columns, width) = card_columns(vec2(ui.available_width(), ui.clip_rect().height()), shown.len());
        ui.spacing_mut().item_spacing = vec2(CARD_GAP, CARD_GAP);
        let together = Together::of(self.completion.grouping, filter, checklist.data.progress.tells_needed());
        let order = if together == Together::AsTheyAre { CardOrder::Game } else { self.completion.order };
        put_in_order(&mut shown, order);
        let row = CardRow { columns, width, order, is_extra_told: false, is_low: false, is_opening_told: false };
        if let Some(regions) = regions
        {
            return self.cards_by_region(ui, checklist, &shown, (row, regions), maps).or(action);
        }
        for section in card_sections(shown, columns, together, order)
        {
            if let Some(head) = section.head
            {
                // The goals together are what a player wants to see on the map.
                let on_map = section.groups.iter().filter(|group| return head == CardHead::Goals && checklist.mapped.contains(&group.key));
                let on_map: Vec<String> = on_map.map(|group| return group.key.clone()).collect();
                if card_section_head(ui, head, section.groups.len(), !on_map.is_empty())
                {
                    action = Some(ChecklistAction::ShowCategoriesOnMap(on_map));
                }
            }
            let is_extra_told = section.head.is_some_and(CardHead::is_extra);
            let is_low = section.head.is_some_and(CardHead::is_later);
            action = self.card_rows(ui, checklist, &section.groups, CardRow { is_extra_told, is_low, ..row }, maps).or(action);
        }
        return action;
    }

    /// The cards of the districts, each city or county under a line of its own.
    fn cards_by_region(
        &self,
        ui: &mut egui::Ui,
        checklist: &Checklist,
        districts: &[&ItemGroup],
        (row, names): (CardRow, &[&str]),
        maps: &mut ListMaps<'_>,
    ) -> Option<ChecklistAction>
    {
        let mut action = None;
        let (regions, complete) = by_region(districts, names, row.order);
        for region in &regions
        {
            let is_open = !self.completion.folded.contains(region.name);
            let clicked = region_line(ui, region, is_open).map(|click| match click
            {
                RegionLineClick::Turn => return ChecklistAction::TurnRegion(region.name.to_string()),
                RegionLineClick::ShowOnMap => return ChecklistAction::ShowRegionOnMap(region.name.to_string()),
            });
            action = clicked.or(action);
            if is_open
            {
                action = self.card_rows(ui, checklist, &region.ready, row, maps).or(action);
                for (opening, waiting) in by_opening(&region.waiting)
                {
                    if let Some(opening) = &opening
                    {
                        let sign = sign_of_standing(ui, When::Later);
                        let words = opening.over_the_cards();
                        let said = Said::from(&hints::completion::CARDS_AFTER).named(words).now(cards_in_words(waiting.len()));
                        head_line(ui, sign, said, waiting.len(), |_| {});
                    }
                    let row = CardRow { is_low: true, is_opening_told: opening.is_some(), ..row };
                    action = self.card_rows(ui, checklist, &waiting, row, maps).or(action);
                }
            }
        }
        if !complete.is_empty()
        {
            card_section_head(ui, CardHead::Standing(When::Done), complete.len(), false);
            action = self.card_rows(ui, checklist, &complete, row, maps).or(action);
        }
        return action;
    }

    /// Cards beside and below each other, with the lists of the open ones.
    fn card_rows(&self, ui: &mut egui::Ui, checklist: &Checklist, groups: &[&ItemGroup], look: CardRow, maps: &mut ListMaps<'_>) -> Option<ChecklistAction>
    {
        let mut action = None;
        let is_open = |group: &ItemGroup| return self.completion.expanded.contains(&group.key);
        let CardRow { columns, width, order, is_extra_told, is_low, is_opening_told } = look;
        for row in groups.chunks(columns)
        {
            let cards = ui.horizontal(|ui| {
                for group in row
                {
                    let state = CardState { figure: figure_of(checklist, group, order), is_open: is_open(group), is_extra_told, is_low, is_opening_told };
                    match group_card(ui, width, group, &sign_of(ui.ctx(), checklist, group), state)
                    {
                        Some(CardClick::Toggle) => action = Some(ChecklistAction::Toggle(group.key.clone())),
                        Some(CardClick::Goal) => action = Some(ChecklistAction::Goal(group.key.clone())),
                        None => {}
                    }
                }
            });
            for group in row.iter().filter(|group| return is_open(group))
            {
                let top = ui.cursor().top();
                if let Some(clicked) = self.group_items(ui, checklist, group, ListHead::BelowItsCard, Some(maps))
                {
                    action = Some(clicked);
                }
                if self.completion.just_opened.as_ref() == Some(&group.key)
                {
                    bring_into_view(ui, cards.response.rect.y_range(), egui::Rangef::new(top, ui.min_rect().bottom()));
                }
            }
        }
        return action;
    }

    /// The lists of these groups below each other, without cards.
    fn lists_alone(&self, ui: &mut egui::Ui, checklist: &Checklist, groups: &[&ItemGroup], mut maps: Option<&mut ListMaps<'_>>) -> Option<ChecklistAction>
    {
        ui.spacing_mut().item_spacing = vec2(CARD_GAP, CARD_GAP);
        let mut action = None;
        let mut has_order = false;
        for group in groups
        {
            let top = ui.cursor().top();
            action = self.group_items(ui, checklist, group, ListHead::Alone { has_order: &mut has_order }, maps.as_deref_mut()).or(action);
            if self.completion.just_opened.as_ref() == Some(&group.key)
            {
                bring_into_view(ui, egui::Rangef::point(top), egui::Rangef::new(top, ui.min_rect().bottom()));
            }
        }
        return action;
    }

    /// The items of an open group, on a plate as wide as the page, with a map of them
    /// where that has room.
    fn group_items(&self, ui: &mut egui::Ui, checklist: &Checklist, group: &ItemGroup, head: ListHead<'_>, maps: Option<&mut ListMaps<'_>>) -> Option<ChecklistAction>
    {
        let mut action = None;
        let search = self.completion.search.trim();
        let drawn: Vec<(&ListedItem, Marking<'_>)> = group
            .items
            .iter()
            .take(group.drawn)
            .map(|item| return (item, self.marking(checklist, &item.category_id, &item.id, item.state)))
            .collect();
        let has_card = matches!(head, ListHead::BelowItsCard);
        // The tiles have no names, so what the search found by its name needs the list.
        let is_said = |item: &ListedItem| return search.is_empty() || is_found_by_a_heading(item, search);
        let board = NumberBoard::of(group, self.completion.nearest_first).filter(|_| return group.items.iter().all(is_said));
        let has_numbers = board.is_some().then_some(!self.completion.numbers_listed);
        let board = board.filter(|_| return !self.completion.numbers_listed);
        let frame = match &head
        {
            // It has the edge of its card, which is lit up while it is open.
            ListHead::BelowItsCard => card_frame(ui).stroke(egui::Stroke::new(1.0_f32, theme::colors(ui).accent)),
            ListHead::Alone { .. } => card_frame(ui),
        };
        frame.show(ui, |ui| {
            if has_card
            {
                ui.set_opacity(super::motion::appearing(ui.ctx(), egui::Id::new("opened_list"), group.key.as_str()));
            }
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            let shared = shared_facts(&group.items);
            let line = HeadOf { checklist, group, listed: &drawn, shared: &shared, is_nearest_first: self.completion.nearest_first, has_numbers, search };
            action = line.show(ui, head);
            if let Some(note) = &group.note
            {
                ui.weak(format!("{note}.")).explained(&hints::completion::STORY_NOTE);
            }
            if group.items.is_empty() && board.is_none()
            {
                if group.note.is_none()
                {
                    let words = nothing_listed(self.completion.filter.where_told(checklist.report.story.is_some()));
                    ui.weak(words).explained(&hints::completion::NOTHING_LISTED);
                }
                return;
            }
            ui.add_space(4.0);
            let places: Vec<MarkerKey> = drawn.iter().map(|(item, _)| return *item).filter(|item| return item.place.is_some()).map(ListedItem::key).collect();
            let tells_distance = group.is_by_distance() || (self.completion.nearest_first && group.can_stand_by_distance());
            let shown = match board
            {
                Some(board) =>
                {
                    let mut all: Vec<(&ListedItem, Marking<'_>)> = Vec::with_capacity(group.total);
                    for item in on_the_board(group)
                    {
                        all.push((item, self.marking(checklist, &item.category_id, &item.id, item.state)));
                    }
                    Shown::Numbers(board, self.cells_of(checklist, group, &all, tells_distance))
                }
                None =>
                {
                    // What a search finds is shown one by one.
                    let is_bunched = group.is_by_distance() && search.is_empty();
                    let sections = self.sections_with_cells(checklist, group, &drawn, tells_distance).into_iter().map(|(section, cells)| {
                        let rows = if is_bunched { bunched(cells, &self.completion.expanded) } else { cells.into_iter().map(ListRow::Item).collect() };
                        return (section, rows);
                    });
                    Shown::Names(NamedList::of(ui, sections.collect(), (&shared, &checklist.venues)))
                }
            };
            let names = match &shown
            {
                Shown::Numbers(board, cells) => board.least_width(ui, cells),
                Shown::Names(list) => list.least_width(ui),
            };
            let plate = ui.available_rect_before_wrap();
            let map_width = maps.as_ref().and_then(|maps| return maps.width_beside((plate.width(), names), &places));
            let map_width = map_width.map(|map| return match &shown
            {
                Shown::Numbers(..) => map,
                Shown::Names(list) => with_spare_room(plate.width(), map, |room| return list.used_of(room)),
            });
            let width = map_width.map_or(plate.width(), |map| return plate.width() - map - GAP);
            let list = ui.allocate_ui(vec2(width, 0.0), |ui| {
                ui.set_width(width);
                return match shown
                {
                    Shown::Numbers(board, cells) => board.show(ui, &cells),
                    Shown::Names(list) => list.show(ui),
                };
            });
            let (asked, in_sight) = list.inner;
            action = asked.or(action.take());
            if let (Some(maps), Some(width)) = (maps, map_width)
            {
                let list = list.response.rect;
                ui.add_space((LEAST_HEIGHT - list.height()).max(0.0));
                let column = Rect::from_min_size(egui::pos2(plate.right() - width, list.top()), vec2(width, list.height().max(LEAST_HEIGHT)));
                let pointed = match &action
                {
                    Some(ChecklistAction::Point(key)) => Some(key.clone()),
                    _ => None,
                };
                let rows = RowsInSight { items: in_sight, leads: tells_distance };
                action = match maps.show(ui, column, ListBeside { key: &group.key, places: &places, rows: &rows, pointed: pointed.as_ref(), has_card })
                {
                    Some(MapClick::Place(MarkerKey { category, item })) => Some(ChecklistAction::ShowOnMap { category, item }),
                    Some(MapClick::Ground) => Some(map_of(group)),
                    None => action.take(),
                };
            }
        });
        return action;
    }

    /// The items by when they can be done, each as the cell that shows it.
    fn sections_with_cells<'c>(&'c self, checklist: &'c Checklist, group: &'c ItemGroup, drawn: &[(&'c ListedItem, Marking<'c>)], tells_distance: bool) -> Vec<(Section, Vec<ItemCell<'c>>)>
    {
        // Of all items, so that a heading counts also those that are not drawn.
        let mut sections = if group.is_by_distance() { sections_by_distance(&group.items) } else { sections_of(&group.items) };
        // Of a list that is not drawn whole, what is drawn is the beginning of its own order.
        if !group.is_by_distance() && !self.completion.nearest_first && drawn.len() >= group.items.len()
        {
            soonest_first(&mut sections, &group.items);
        }
        let mut cells: Vec<Option<ItemCell<'c>>> = self.cells_of(checklist, group, drawn, tells_distance).into_iter().map(Some).collect();
        let with_cells = sections.into_iter().map(|section| {
            let its_own = section.items.iter().filter_map(|index| return cells.get_mut(*index)?.take());
            let its_own = its_own.map(|cell| return ItemCell { is_reason_told: section.is_reason_told, ..cell }).collect();
            return (section, its_own);
        });
        return with_cells.collect();
    }

    /// Each of these items as it is shown.
    fn cells_of<'c>(&'c self, checklist: &'c Checklist, group: &'c ItemGroup, drawn: &[(&'c ListedItem, Marking<'c>)], tells_distance: bool) -> Vec<ItemCell<'c>>
    {
        let lit = self.completion.lit_place.as_ref();
        let has_boxes = drawn.iter().any(|(_, marking)| return !matches!(marking, Marking::Refused(_)));
        // Missions are told apart by who gives them; a hundred pigeons all look the same.
        let look_alike = group.category.as_ref().is_some_and(|category| return !checklist.has_icons_by_item(*category));
        let shared = shared_beginnings(drawn.iter().map(|(item, _)| return item.name.as_str()));
        let is_note_told = shared_facts(&group.items).note.is_some();
        // Missions of one list mostly wait for the one above them. How many are left until then
        // says more than its name, line after line.
        let names: std::collections::BTreeSet<&str> = group.items.iter().map(|item| return item.name.as_str()).collect();
        let cells = drawn.iter().map(|(item, marking)| {
            // What has no place keeps the column free, so that the names stand below each other.
            let distance = item.distance().and_then(|distance| return distance_in_words(distance, checklist.is_in_metres));
            let category = checklist.report.categories.iter().position(|category| return category.id == item.category_id);
            return ItemCell {
                item: *item,
                width: 0.0,
                is_mapped: checklist.is_on_map(&item.category_id, &item.id),
                can_be_visited: checklist.has_world && item.place.is_some(),
                look: category.filter(|_| return !look_alike).map(|index| {
                    return look_of(checklist, index, &item.category_id).with_icon(checklist.icon_of_item(&item.category_id, &item.id));
                }),
                is_mixed: group.category.is_none(),
                marking: *marking,
                has_boxes,
                is_reason_told: false,
                waits_in_list: group.category.is_some() && waits_for(item).is_some_and(|(_, after)| return after.iter().any(|name| return names.contains(name.as_str()))),
                tells_how: item.place.is_none() && !is_note_told,
                distance: tells_distance.then(|| return distance.unwrap_or_default()),
                is_lit: lit.is_some_and(|lit| return lit.category == item.category_id && lit.item == item.id),
                below: None,
                titled_by: None,
                shares_its_beginning: item.name.split_once(": ").is_some_and(|(beginning, _)| return shared.contains(beginning)),
                search: self.completion.search.trim(),
            };
        });
        return cells.collect();
    }

    fn marking<'a>(&self, checklist: &'a Checklist, category: &str, item: &str, state: MarkerState) -> Marking<'a>
    {
        let is_counted_only = checklist
            .report
            .categories
            .iter()
            .any(|report| return report.id == category && report.unknown_reason.is_some());
        if !is_counted_only && (state == MarkerState::Unknown || checklist.report.is_marked_by_hand(category, item))
        {
            return Marking::ByHand(self.completion.marks.get(category, item));
        }
        return match checklist.unmarkable.get(&(category.to_string(), item.to_string()))
        {
            Some(reason) => Marking::Refused(reason),
            None => self.marks_refused(&checklist.save).map_or_else(
                || return Marking::InSave { wanted: self.completion.save_marks.wanted(category, item) },
                Marking::Refused,
            ),
        };
    }
}

/// What each of these is remembered by while it is open.
fn keys_of(groups: &[ItemGroup]) -> Vec<String>
{
    return groups.iter().map(|group| return group.key.clone()).collect();
}

/// How cards stand beside each other, and what of them is told above them.
#[derive(Clone, Copy)]
struct CardRow
{
    columns: usize,
    width: f32,
    order: CardOrder,
    is_extra_told: bool,
    is_low: bool,
    is_opening_told: bool,
}

/// The figure in the corner of a card: what the cards are put in order by, or what
/// is said nowhere else.
fn figure_of(checklist: &Checklist, group: &ItemGroup, order: CardOrder) -> Option<CardFigure>
{
    return match order
    {
        CardOrder::Nearest => distance_in_words(NearestItem::of(group)?.way()?, checklist.is_in_metres).map(CardFigure::Distance),
        // What a district or a person is worth stands nowhere else.
        _ if order == CardOrder::MostToGain || group.category.is_none() => group.worth_in_figures().map(CardFigure::Worth),
        _ => None,
    };
}

/// The line over items that can be done at the same time.
fn section_head(ui: &mut egui::Ui, head: &SectionHead, count: usize)
{
    let sign = sign_of_standing(ui, head.when);
    let items = counted(count, "item", "items");
    head_line(ui, sign, head.hint().named(head.text.as_str()).now(items), count, |_| {});
}

fn cards_in_words(count: usize) -> String
{
    return if count == 1 { "1 card".to_string() } else { format!("{count} cards") };
}

/// What stands over the cards of one section, and how many they are. Returns
/// whether the button to the map was clicked, where one is wanted.
fn card_section_head(ui: &mut egui::Ui, head: CardHead, count: usize, has_map_button: bool) -> bool
{
    let sign = match head
    {
        CardHead::Standing(when) => sign_of_standing(ui, when),
        CardHead::Goals => (Icon::StarFilled, theme::colors(ui).accent),
        CardHead::Needed => (Icon::Flag, theme::colors(ui).accent),
        CardHead::Extra => (Icon::Plus, theme::colors(ui).muted),
        CardHead::NeededLater | CardHead::ExtraLater => sign_of_standing(ui, When::Later),
    };
    let mut is_map_wanted = false;
    head_line(ui, sign, head.hint().now(cards_in_words(count)), count, |ui| {
        if has_map_button
        {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let hint = &hints::completion::MAP_OF_GOALS;
                is_map_wanted = labeled_button(ui, Icon::Map, hint.name, Weight::Plain).explained(hint).clicked();
            });
        }
    });
    return is_map_wanted;
}

fn sign_of_standing(ui: &egui::Ui, when: When) -> (Icon, egui::Color32)
{
    let colors = theme::colors(ui);
    return match when
    {
        When::Now => (Icon::Play, colors.accent),
        When::Later => (Icon::Clock, colors.muted),
        When::Unsaid => (Icon::Flag, colors.muted),
        When::Missed => (Icon::Close, colors.danger),
        When::Done => (Icon::Check, colors.done),
    };
}

/// A sign, the words of what is said about them, how many they stand for, and what is at the
/// end of the line.
fn head_line(ui: &mut egui::Ui, (icon, color): (Icon, egui::Color32), said: Said<'_>, count: usize, end: impl FnOnce(&mut egui::Ui))
{
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        let sign = icon.show(ui, 14.0, color);
        let count = theme::muted(ui, count.to_string());
        // The count keeps its place behind a reason that is cut off.
        let room = ui.available_width() - 40.0;
        let words = ui.scope(|ui| {
            ui.set_max_width(room);
            return ui.add(egui::Label::new(theme::strong(ui, said.name(), theme::SMALL_SIZE)).truncate());
        });
        let count = ui.label(count);
        words.inner.union(sign).union(count).explained(said);
        end(ui);
    });
}

/// The saves from before the shown one, and the times of playing they were written in.
#[derive(Clone, Copy)]
struct Past<'a>
{
    history: Option<&'a SaveHistory>,
    sessions: &'a [SessionProgress],
}

/// What is told about the save beside the list of items: its figures, and the
/// cards.
fn figures(
    ui: &mut egui::Ui,
    checklist: &Checklist,
    page: (PageShape, Narrowed<'_>),
    past: Past<'_>,
    since: &mut SincePanelState,
) -> Option<ChecklistAction>
{
    ui.spacing_mut().item_spacing.y = CARD_GAP;
    let action = self::summary::summary(ui, checklist, past.sessions, since).map(ChecklistAction::ListRegion);
    return cards(ui, checklist, page, past, since).or(action);
}

/// What changed since the save before, and where the save stands in the story. On a
/// narrow page they are below the list, which is what the page is for.
fn cards(
    ui: &mut egui::Ui,
    checklist: &Checklist,
    (shape, narrowed): (PageShape, Narrowed<'_>),
    past: Past<'_>,
    since: &mut SincePanelState,
) -> Option<ChecklistAction>
{
    let mut action = None;
    if shape == PageShape::OneSide
    {
        action = next_card(ui, checklist, narrowed, FEW_KINDS);
    }
    // What was just done is what a player comes to see after a session.
    let action = self::since::since_card(ui, checklist, since, past.history).or(action);
    let action = self::session_list::sessions_card(ui, checklist, past.sessions, since).or(action);
    let action = self::story_card::story_card(ui, checklist).or(action);
    if shape != PageShape::TwoSides
    {
        self::skills_card::skills_card(ui, checklist);
    }
    return action;
}

/// The way the save came. Beside a list with cards at both sides it is the last
/// card of a column, so it is open unless somebody folded it in.
fn chart_card(
    ui: &mut egui::Ui,
    checklist: &Checklist,
    shape: PageShape,
    history: Option<&SaveHistory>,
    (since, chart): (&mut SincePanelState, &mut HistoryPanelState),
)
{
    chart.is_open = chart.chosen.unwrap_or(shape == PageShape::TwoSides);
    self::history_chart::progress_over_saves(ui, chart, since, checklist, history);
}

/// What the tile of a group shows: a category has the colour and the sign it
/// has on the map.
fn sign_of<'c>(context: &egui::Context, checklist: &'c Checklist, group: &ItemGroup) -> GroupSign<'c>
{
    if let Some(category) = group.category
    {
        return GroupSign::Category(look_of(checklist, category, &group.key), group.when());
    }
    if group.is_by_distance()
    {
        return GroupSign::Icon(Icon::Locate);
    }
    let kinds = kinds_left(checklist, &group.kinds);
    return match look_of_person(context, checklist, group)
    {
        Some(look) => GroupSign::Person(look, group.when(), kinds),
        None => GroupSign::Kinds(kinds),
    };
}

/// The icon that the game has for the one who gives what is in the group.
fn look_of_person<'c>(context: &egui::Context, checklist: &'c Checklist, group: &ItemGroup) -> Option<CategoryLook<'c>>
{
    let icon = checklist.icons.as_ref()?.of_person(group.person()?)?;
    GameIcon::named(context, icon)?;
    let category = group.kinds.first().map_or(0, |kind| return kind.category);
    return Some(CategoryLook::new(category, None).with_icon(Some(icon)));
}

/// The same for a list without a card. It goes by what is listed, for the rest of
/// the group is not told of there.
fn sign_of_list<'c>(context: &egui::Context, checklist: &'c Checklist, group: &ItemGroup) -> GroupSign<'c>
{
    return match group.category
    {
        Some(category) => GroupSign::Category(look_of(checklist, category, &group.key), group.when_listed()),
        None if group.items.is_empty() || group.is_by_distance() => sign_of(context, checklist, group),
        None => match look_of_person(context, checklist, group)
        {
            Some(look) => GroupSign::Person(look, group.when_listed(), kinds_left(checklist, &group.listed_kinds)),
            None => GroupSign::Kinds(kinds_left(checklist, &group.listed_kinds)),
        },
    };
}

fn kinds_left<'c>(checklist: &'c Checklist, kinds: &[Kind]) -> Vec<KindLeft<'c>>
{
    let kinds = kinds.iter().filter_map(|kind| {
        let category = checklist.report.categories.get(kind.category)?;
        return Some(KindLeft {
            look: look_of(checklist, kind.category, &category.id),
            name: &category.name,
            left: kind.left,
            now: kind.now,
            is_later: kind.is_later(),
        });
    });
    return kinds.collect();
}

/// What the category at `category` in the checklist looks like.
pub(super) fn look_of<'c>(checklist: &'c Checklist, category: usize, id: &str) -> CategoryLook<'c>
{
    return CategoryLook::new(category, checklist.symbols.get(id).map(String::as_str)).with_icon(checklist.icon_of(id));
}

/// `+14 with this save`, when it has more than the one before it. True once it was
/// clicked: this tab shows what was done as soon as it is open.
pub(super) fn gained_line(ui: &mut egui::Ui, since: &SincePanelState) -> bool
{
    return self::since::gained_line(ui, since);
}

/// The game's own percentage with its bar of categories, and the one of them that
/// was clicked.
pub(super) fn game_percentage(ui: &mut egui::Ui, checklist: &Checklist) -> Option<String>
{
    return self::summary::game_percentage(ui, checklist);
}

/// The last few times of playing with what each brought. Returns whether one was clicked.
pub(super) fn last_sessions(ui: &mut egui::Ui, checklist: &Checklist, sessions: &[SessionProgress], most: usize) -> bool
{
    return self::session_list::last_sessions(ui, checklist, sessions, most);
}

/// Draw the lines this tab shares with others. One that is wider than the
/// window is cut off there, and does not widen everything below it.
fn kept_in_width(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui))
{
    let mut lines = ui.new_child(UiBuilder::new().max_rect(ui.available_rect_before_wrap()));
    draw(&mut lines);
    let height = lines.min_rect().height();
    ui.allocate_space(vec2(ui.available_width(), height));
}

/// Whether the map shows only what is missing, and only what can be done now, to
/// show what this filter lists. It has no filter for what is done, ends or is
/// missed, and shows that among the rest of the category.
fn on_the_map(filter: ChecklistFilter) -> (bool, bool)
{
    return match filter
    {
        ChecklistFilter::Now | ChecklistFilter::Ending => (true, true),
        ChecklistFilter::ToDo | ChecklistFilter::Missed => (true, false),
        ChecklistFilter::All | ChecklistFilter::Done => (false, false),
    };
}

/// What a search says that finds nothing of the kind that is listed: `found` items
/// have the name, and all of them are of another kind.
fn nothing_found(filter: ChecklistFilter, found: usize) -> String
{
    let kind = match filter
    {
        ChecklistFilter::ToDo => "left to do",
        ChecklistFilter::Now => "open now",
        ChecklistFilter::Ending => "about to end",
        ChecklistFilter::Missed => "missed",
        ChecklistFilter::Done => "done",
        ChecklistFilter::All => return "Nothing is found.".to_string(),
    };
    return match found
    {
        0 => "Nothing is found.".to_string(),
        1 => format!("1 item is found, and it is not {kind}."),
        found => format!("{} items are found, and none of them is {kind}.", thousands(found)),
    };
}

/// What stands where the list has nothing to show.
fn nothing_listed(filter: ChecklistFilter) -> &'static str
{
    return match filter
    {
        ChecklistFilter::ToDo => "Nothing left to do here.",
        ChecklistFilter::Now => "Nothing here can be done now.",
        ChecklistFilter::Ending => "Nothing that can be done now ends later in the story.",
        ChecklistFilter::Missed => "Nothing here is missed.",
        ChecklistFilter::All => "There are no items here.",
        ChecklistFilter::Done => "Nothing done here yet.",
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::listing::OpenNow;
    use super::super::super::window::KnownPlace;

    #[test]
    fn a_wider_page_has_more_beside_the_checklist()
    {
        let shapes = [700.0, 1010.0, 2300.0].map(PageShape::of);
        assert_eq!(shapes, [PageShape::Stacked, PageShape::OneSide, PageShape::TwoSides]);
        // The checklist keeps the room of its cards between the two sides.
        assert!(BOTH_SIDES - FIGURES_WIDTH - NEXT_WIDTH > SIDE_BY_SIDE - FIGURES_WIDTH);
    }

    #[test]
    fn the_map_opens_with_the_filter_of_the_list()
    {
        let shown = [ChecklistFilter::ToDo, ChecklistFilter::Now, ChecklistFilter::All, ChecklistFilter::Done].map(on_the_map);
        assert_eq!(shown, [(true, false), (true, true), (false, false), (false, false)]);
    }

    #[test]
    fn a_search_tells_what_it_found_under_the_other_filters()
    {
        assert_eq!(nothing_found(ChecklistFilter::ToDo, 0), "Nothing is found.");
        assert_eq!(nothing_found(ChecklistFilter::ToDo, 10), "10 items are found, and none of them is left to do.");
        assert_eq!(nothing_found(ChecklistFilter::Missed, 1), "1 item is found, and it is not missed.");
    }

    #[test]
    fn a_handful_is_listed_without_cards_that_would_say_it_twice()
    {
        let asked = |filter: ChecklistFilter, is_searching: bool| return Asked { filter, is_searching, found: 10, is_by_distance: false };
        for filter in [ChecklistFilter::Ending, ChecklistFilter::Missed]
        {
            assert!(!asked(filter, false).has_cards(4), "{filter:?}");
        }
        for filter in [ChecklistFilter::ToDo, ChecklistFilter::Now, ChecklistFilter::All, ChecklistFilter::Done]
        {
            assert!(asked(filter, false).has_cards(4), "{filter:?} can be much");
            assert!(!asked(filter, false).has_cards(1), "a single group can not be closed");
            assert!(!asked(filter, true).has_cards(4), "a search under {filter:?}");
            let by_distance = Asked { is_by_distance: true, ..asked(filter, false) };
            assert!(!by_distance.has_cards(2), "the list by distance is open, with what has no place below it");
        }
        let is_picked = |filter: ChecklistFilter| return asked(filter, false).is_picked();
        assert!(is_picked(ChecklistFilter::Now) && is_picked(ChecklistFilter::Done), "a card with nothing of it only stands in the way");
        assert!(!is_picked(ChecklistFilter::ToDo) && !is_picked(ChecklistFilter::All));
    }

    #[test]
    fn the_map_below_a_handful_marks_what_is_listed_and_has_a_place()
    {
        let item = |id: &str, place: Option<KnownPlace>| {
            return ListedItem {
                category_id: "jumps".to_string(),
                category: "Jumps".to_string(),
                id: id.to_string(),
                name: id.to_string(),
                state: MarkerState::Missing,
                place,
                is_needed: None,
                worth: None,
                hint: String::new(),
                standing: None,
                person: None,
                characters: Vec::new(),
            };
        };
        let group = |key: &str, items: Vec<ListedItem>| {
            return ItemGroup {
                key: key.to_string(),
                name: key.to_string(),
                done: 0,
                total: 9,
                percent: 0.0,
                left: "9 missing".to_string(),
                open: OpenNow::default(),
                is_extra: false,
                is_goal: false,
                gain: None,
                worth: 0.0,
                category: Some(0),
                region: None,
                kinds: Vec::new(),
                listed_kinds: Vec::new(),
                items,
                beside: None,
                drawn: usize::MAX,
                note: None,
            };
        };
        let pier = || return Some(KnownPlace { area: None, region: None, beside: None, distance: None, near: None });
        let groups = [group("one", vec![item("placed", pier()), item("unknown", None)]), group("two", vec![item("other", pier())])];
        let marked: Vec<String> = places_listed(&groups).into_iter().map(|key| return key.item).collect();
        assert_eq!(marked, ["placed", "other"]);
        assert!(places_listed(&[group("skills", vec![item("driving", None)])]).is_empty(), "then there is no map at all");
    }

    #[test]
    fn a_map_stands_below_a_short_list_and_not_below_a_long_one()
    {
        let below = |height: f32, places: Vec<MarkerKey>| {
            let context = egui::Context::default();
            let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 1000.0));
            let mut found = None;
            let _ = context.run(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |context| {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| {
                    let list = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| return ui.allocate_space(vec2(100.0, height)));
                    found = LandBelow::of(&list, || return places.clone());
                });
            });
            return found.map(|below| return below.room);
        };
        let place = || return vec![MarkerKey { category: "jumps".to_string(), item: "one".to_string() }];
        let room = below(400.0, place()).expect("more than half of the page is free");
        assert!((room.top() - (400.0 + CARD_GAP)).abs() < 1.0 && (room.bottom() - 1000.0).abs() < 1.0, "{room:?}");
        assert_eq!(below(1000.0 - LEAST_LAND, place()), None, "the gap takes a part of the room");
        assert_eq!(below(4000.0, place()), None);
        assert_eq!(below(400.0, Vec::new()), None, "nothing to show");
    }
}
