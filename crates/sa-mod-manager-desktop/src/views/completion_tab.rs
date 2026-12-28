//! The Completion tab: how far the save is and where it stands in the story at
//! the left, and beside it the checklist, a card for each group of items. A wide
//! window has what to do next at the right.

use eframe::egui::{self, Margin, Rect, UiBuilder, vec2};
use self::card_sections::{CardHead, Together, card_sections, put_in_order};
use self::controls::{ControlClick, Offered, ViewSettings, controls};
use self::group_cards::{CardState, GroupSign, KindLeft, card_columns, columns_in, group_card, list_tile};
use self::item_cell::{ItemCell, Marking, items_to_mark};
use self::listing::{ItemGroup, Kind, ListedItem, ListingRequest, MapPart, filter_counts, listed_groups, region_figures};
use self::next_card::{Narrowed, nearest_of_each_kind, next_card};
use self::opened_list::bring_into_view;
use self::region_table::{RegionClick, WantedList, fits_a_table, region_head, region_table};
use self::sections::{SectionHead, When, sections_by_distance, sections_of};
use super::super::state::UiTab;
use super::super::theme;
use super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping, GameIcon, HistoryPanelState, ManagerWindow, MarkWish, MarkerKey, SincePanelState, Wish};
use super::cards::{CARD_GAP, card_frame};
use super::chips::Chip;
use super::compact_text::{as_sentence, distance_in_words};
use super::icons::{Icon, Weight, icon_button, labeled_button};
use super::map_view::land_around::LEAST_LAND;
use super::save_editor::WantedItem;
use super::save_picker::PickerStatus;
use super::scroll_fade::{FadedEnds, show_faded, show_faded_at};
use super::state_marks::CategoryLook;
use crate::capabilities::world_map::MarkerState;
use crate::workspace::SaveHistory;

mod card_sections;
mod controls;
mod export;
mod group_cards;
mod history_chart;
mod item_cell;
mod item_row;
mod listing;
mod next_card;
mod opened_list;
mod region_table;
mod sections;
mod since;
mod skills_card;
mod story_card;
mod summary;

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

/// The narrowest column an item's name still reads well in.
const ITEM_COLUMN_WIDTH: f32 = 330.0;
const ITEM_COLUMN_GAP: f32 = 12.0;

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

/// The places of what is listed, for a map to mark; none for what has no known one.
fn places_listed(groups: &[ItemGroup]) -> Vec<MarkerKey>
{
    let items = groups.iter().flat_map(|group| return &group.items);
    return items.filter(|item| return item.place.is_some()).map(ListedItem::key).collect();
}

/// What was asked for, as far as it decides how the groups are shown.
#[derive(Clone, Copy)]
struct Asked
{
    filter: ChecklistFilter,
    is_searching: bool,
    /// How many items the search finds, whether the filter lists them or not.
    found: usize,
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
        return groups > 1 && !self.is_handful();
    }
}

/// How the list of a group stands on the page.
enum ListHead<'t>
{
    /// Below the card that opened it.
    BelowItsCard,
    /// Without a card, so that it can not be closed. It explains only what the
    /// lists above it have not.
    Alone(&'t mut Explained),
}

/// What the lists of a page have said about a click on a name and on a box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Explained
{
    names: bool,
    marking: bool,
    refusal: bool,
}

impl Explained
{
    /// Whether a list has something new to explain, which is explained then.
    fn is_new(&mut self, is_mapped: bool, can_mark: bool) -> bool
    {
        let before = *self;
        self.names |= is_mapped;
        self.marking |= can_mark;
        self.refusal |= !can_mark;
        return *self != before;
    }
}

/// What the user clicked in the checklist, applied after it is drawn.
enum ChecklistAction
{
    Toggle(String),
    /// Whether the lists begin with what lies nearest.
    NearestFirst(bool),
    ShowOnMap { category: String, item: String },
    /// Open the save editor on the item's record.
    Edit { category: String, item: String },
    /// Keep the user's own mark for an item the save says nothing about.
    Mark { category: String, item: String, done: bool },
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
    /// Open the map on the region that is listed.
    ShowRegionOnMap,
    /// Open the map on this category alone, with the filter and the region of the list.
    ShowCategoryOnMap(String),
    /// Open the map on this part of the game, with the filter of the list.
    ShowPartOnMap(MapPart),
    /// The pointer is on this item: a map on the page shows where it is.
    Point(MarkerKey),
    /// List what can be done now by its distance.
    ListNearest,
    /// Open the map with a way through what can be done now.
    PlanRoute,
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
        return checklist.map_or(self.completion.is_loading(), |checklist| return !checklist.players.is_empty());
    }

    /// What to do next in the game, for another page.
    pub(super) fn next_up(&mut self, ui: &mut egui::Ui, most: usize)
    {
        let Some(checklist) = self.completion.checklist.take() else
        {
            return;
        };
        let everywhere = Narrowed { counted_only: false, region: None, character: None };
        match next_card(ui, &checklist, everywhere, most)
        {
            Some(ChecklistAction::ListNearest) =>
            {
                (self.completion.region, self.completion.character) = (None, None);
                self.completion.counted_only = false;
                self.list_nearest();
                self.tab = UiTab::Completion;
            }
            Some(ChecklistAction::PlanRoute) =>
            {
                (self.map_panel.region, self.map_panel.character) = (None, None);
                self.plan_route_through_the_rest(checklist.report.story.is_some());
            }
            Some(ChecklistAction::ShowOnMap { category, item }) => self.open_map_marker(map_link(&checklist, &category, &item)),
            Some(ChecklistAction::Point(marker)) => self.map_panel.pointed = Some(marker),
            _ => {}
        }
        self.completion.checklist = Some(checklist);
    }

    /// What that list names, for a map to mark.
    pub(super) fn nearest_to_do(&self, most: usize) -> Vec<MarkerKey>
    {
        let everywhere = Narrowed { counted_only: false, region: None, character: None };
        let checklist = self.completion.checklist.as_ref();
        return checklist.map(|checklist| return nearest_of_each_kind(checklist, everywhere, most)).unwrap_or_default();
    }

    fn list_nearest(&mut self)
    {
        self.completion.grouping = ChecklistGrouping::Nearest;
        self.completion.filter = ChecklistFilter::Now;
        self.completion.search.clear();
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
        let shown = self.completion.checklist.as_ref().map(|checklist| return checklist.save.clone());
        kept_in_width(ui, |ui| {
            self.save_picker(ui, &PickerStatus {
                shown: shown.as_ref(),
                is_loading: self.completion.is_loading(),
                reading: "Reading the save...",
            });
            self.save_marks_bar(ui);
        });
        ui.add_space(4.0);
        if let Some(error) = self.completion.error.clone()
        {
            let is_shown = self.completion.checklist.is_some();
            self.page_failure(ui, "The checklist cannot be shown", &error, is_shown);
        }
        let Some(checklist) = &self.completion.checklist else
        {
            return;
        };
        let history = self.save_panel.history.as_ref();
        let by_region = region_figures(checklist, self.completion.counted_only && checklist.data.progress.tells_needed());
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
        let counts = filter_counts(checklist, &request(grouping.unwrap_or_default()));
        let mut listed = grouping.map(|grouping| return (grouping, listed_groups(checklist, &request(grouping))));
        for group in listed.iter_mut().flat_map(|(_, groups)| return groups).filter(|_| return self.completion.nearest_first)
        {
            group.put_nearest_first();
        }
        let asked = Asked { filter, is_searching: !search.is_empty(), found: counts.of(ChecklistFilter::All) };
        let is_table = |grouping: &ChecklistGrouping| {
            return *grouping == ChecklistGrouping::Region && !asked.is_searching && fits_a_table(offered.regions.len());
        };
        let has_table = listed.as_ref().is_some_and(|(grouping, _)| return is_table(grouping));
        let has_cards = !has_table && listed.as_ref().is_some_and(|(_, groups)| {
            return asked.has_cards(groups.iter().filter(|group| return asked.shows(group)).count());
        });
        let mut action = None;
        // The list borrows the whole panel, so these two are out of it meanwhile.
        let mut since = std::mem::take(&mut self.completion.since);
        let mut chart = std::mem::take(&mut self.completion.history);
        let shape = PageShape::of(ui.available_width());
        let narrowed = Narrowed { counted_only, region: region.map(|(name, _)| return name), character };
        if shape != PageShape::Stacked
        {
            let frame = egui::Frame::new().inner_margin(Margin { left: 0, right: 14, top: 0, bottom: 0 });
            let side = egui::SidePanel::left("completion_figures").frame(frame).resizable(false).show_separator_line(false);
            let width = FIGURES_WIDTH.min(ui.available_width() * FIGURES_SHARE);
            side.exact_width(width).show_inside(ui, |ui| {
                show_faded(ui, egui::ScrollArea::vertical().id_salt("completion_figures_scroll").auto_shrink([false, false]), |ui| {
                    action = figures(ui, checklist, (shape, narrowed), history, (&mut since, &mut chart));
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
                });
            });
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
        let clicked = controls(ui, settings, &offered, &counts, has_cards);
        ui.add_space(4.0);
        let area = egui::ScrollArea::vertical().id_salt("completion_scroll").auto_shrink([false, false]);
        let list = show_faded_at(ui, area, if has_table { FadedEnds::Lower } else { FadedEnds::Both }, |ui| {
            // What is searched for comes first.
            if shape == PageShape::Stacked && !asked.is_searching
            {
                action = self::summary::summary(ui, checklist, &since).map(ChecklistAction::ListRegion);
                ui.add_space(CARD_GAP);
            }
            match &listed
            {
                Some((grouping, _)) if is_table(grouping) =>
                {
                    action = region_table(ui, checklist, &by_region, filter).map(ChecklistAction::ListRegion).or(action.take());
                }
                Some((grouping, listed)) =>
                {
                    if let Some((name, tally)) = region.filter(|_| return *grouping != ChecklistGrouping::Region)
                    {
                        action = match region_head(ui, name, tally)
                        {
                            Some(RegionClick::ShowOnMap) => Some(ChecklistAction::ShowRegionOnMap),
                            Some(RegionClick::Leave) => Some(ChecklistAction::ListRegion(WantedList { region: None, category: None })),
                            None => action.take(),
                        };
                        ui.add_space(4.0);
                    }
                    action = self.checklist_groups(ui, checklist, listed, asked).or(action.take());
                }
                None =>
                {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.weak("Reading from the game's files where the items are...");
                });
                    }
                }
                if shape == PageShape::Stacked && !asked.is_searching
                {
                    ui.add_space(CARD_GAP);
                    ui.spacing_mut().item_spacing.y = CARD_GAP;
                    action = cards(ui, checklist, (shape, narrowed), history, (&mut since, &mut chart)).or(action.take());
                }
            });
        (self.completion.since, self.completion.history) = (since, chart);
        // The map shows what stands above it: the handful that is listed, or else what is next.
        let has_handful = asked.is_handful() && !has_table;
        let below = LandBelow::of(&list, || {
            return match &listed
            {
                Some((_, groups)) if has_handful => places_listed(groups),
                _ => nearest_of_each_kind(checklist, narrowed, MOST_KINDS),
            };
        });
        let title = has_handful.then_some("Where they are");
        // It is in view now, unless the places are still being read.
        if listed.is_some()
        {
            self.completion.just_opened = None;
        }
        match (clicked, &listed)
        {
            (Some(ControlClick::OpenAll), Some((_, listed))) =>
            {
                self.completion.expanded.extend(listed.iter().map(|group| return group.key.clone()));
            }
            (Some(ControlClick::CloseAll), _) => self.completion.expanded.clear(),
            (Some(ControlClick::Export), Some((grouping, listed))) =>
            {
                let exported = self::export::exported_list(&self.completion, *grouping, checklist, listed);
                self.export_checklist(&exported);
                self.land_below_the_list(ui, title, below);
                return;
            }
            (Some(ControlClick::OpenAll | ControlClick::Export), None) | (None, _) => {}
        }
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
            Some(ChecklistAction::List(filter)) =>
            {
                (self.completion.filter, self.completion.grouping) = (filter, ChecklistGrouping::Category);
                // The card counts everything, so nothing else may hide a part of it.
                self.completion.counted_only = false;
                self.completion.region = None;
                self.completion.search.clear();
            }
            Some(ChecklistAction::NearestFirst(is_first)) => self.completion.nearest_first = is_first,
            Some(ChecklistAction::ListEveryHit) => self.completion.filter = ChecklistFilter::All,
            Some(ChecklistAction::ListRegion(WantedList { region, category })) =>
            {
                self.completion.region = region;
                self.completion.grouping = ChecklistGrouping::Category;
                self.completion.search.clear();
                self.completion.just_opened.clone_from(&category);
                self.completion.expanded.extend(category);
            }
            Some(ChecklistAction::ShowRegionOnMap) =>
            {
                self.map_panel.clear_filters();
                self.map_panel.region.clone_from(&self.completion.region);
                self.map_panel.character.clone_from(&self.completion.character);
                self.map_panel.fit_wanted = true;
                self.tab = UiTab::Map;
            }
            Some(ChecklistAction::ShowCategoryOnMap(category)) =>
            {
                let filter = self.completion.filter.where_told(checklist.report.story.is_some());
                let (only_missing, only_now) = on_the_map(filter);
                self.map_panel.show_alone(category, only_missing);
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
            Some(ChecklistAction::PlanRoute) =>
            {
                self.map_panel.region.clone_from(&self.completion.region);
                self.map_panel.character.clone_from(&self.completion.character);
                self.plan_route_through_the_rest(checklist.report.story.is_some());
            }
            Some(ChecklistAction::ShowOnMap { category, item }) => self.open_map_marker(map_link(checklist, &category, &item)),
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
        self.land_below_the_list(ui, title, below);
    }

    /// The map in the room that the list leaves.
    fn land_below_the_list(&mut self, ui: &mut egui::Ui, title: Option<&str>, below: Option<LandBelow>)
    {
        if let Some(LandBelow { room, places }) = below
        {
            ui.allocate_new_ui(UiBuilder::new().max_rect(room), |ui| self.land_around(ui, room.height(), title, &places));
        }
    }

    /// The groups: their cards with the lists of the open ones, or the lists alone.
    fn checklist_groups(&self, ui: &mut egui::Ui, checklist: &Checklist, groups: &[ItemGroup], asked: Asked) -> Option<ChecklistAction>
    {
        let mut action = None;
        let Asked { filter, is_searching, found } = asked;
        let mut shown: Vec<&ItemGroup> = groups.iter().filter(|group| return asked.shows(group)).collect();
        if shown.is_empty() && asked.is_picked()
        {
            ui.weak(if is_searching { nothing_found(filter, found) } else { nothing_listed(filter).to_string() });
            if is_searching && found > 0 && labeled_button(ui, Icon::Search, "Show what is found", Weight::Plain).clicked()
            {
                action = Some(ChecklistAction::ListEveryHit);
            }
        }
        if !asked.has_cards(shown.len())
        {
            return self.lists_alone(ui, checklist, &shown).or(action);
        }
        let is_open = |group: &ItemGroup| return self.completion.expanded.contains(&group.key);
        let (columns, width) = card_columns(vec2(ui.available_width(), ui.clip_rect().height()), shown.len());
        ui.spacing_mut().item_spacing = vec2(CARD_GAP, CARD_GAP);
        let together = Together::of(self.completion.grouping, checklist.data.progress.tells_needed());
        if together != Together::AsTheyAre
        {
            put_in_order(&mut shown, self.completion.order);
        }
        for section in card_sections(shown, columns, together)
        {
            if let Some(head) = section.head
            {
                card_section_head(ui, head, section.groups.len());
            }
            let is_extra_told = section.head == Some(CardHead::Extra);
            for row in section.groups.chunks(columns)
            {
                let cards = ui.horizontal(|ui| {
                    for group in row
                    {
                        let state = CardState { is_open: is_open(group), is_extra_told };
                        if group_card(ui, width, group, &sign_of(ui.ctx(), checklist, group), state)
                        {
                            action = Some(ChecklistAction::Toggle(group.key.clone()));
                        }
                    }
                });
                for group in row.iter().filter(|group| return is_open(group))
                {
                    let top = ui.cursor().top();
                    if let Some(clicked) = self.group_items(ui, checklist, group, ListHead::BelowItsCard)
                    {
                        action = Some(clicked);
                    }
                    if self.completion.just_opened.as_ref() == Some(&group.key)
                    {
                        bring_into_view(ui, cards.response.rect.y_range(), egui::Rangef::new(top, ui.min_rect().bottom()));
                    }
                }
            }
        }
        return action;
    }

    /// The lists of these groups below each other, without cards.
    fn lists_alone(&self, ui: &mut egui::Ui, checklist: &Checklist, groups: &[&ItemGroup]) -> Option<ChecklistAction>
    {
        ui.spacing_mut().item_spacing = vec2(CARD_GAP, CARD_GAP);
        let mut action = None;
        let mut explained = Explained::default();
        for group in groups
        {
            let top = ui.cursor().top();
            action = self.group_items(ui, checklist, group, ListHead::Alone(&mut explained)).or(action);
            if self.completion.just_opened.as_ref() == Some(&group.key)
            {
                bring_into_view(ui, egui::Rangef::point(top), egui::Rangef::new(top, ui.min_rect().bottom()));
            }
        }
        return action;
    }

    /// The items of an open group, on a plate as wide as the page.
    fn group_items(&self, ui: &mut egui::Ui, checklist: &Checklist, group: &ItemGroup, head: ListHead<'_>) -> Option<ChecklistAction>
    {
        let mut action = None;
        let drawn: Vec<(&ListedItem, Marking<'_>)> = group
            .items
            .iter()
            .take(group.drawn)
            .map(|item| return (item, self.marking(checklist, &item.category_id, &item.id, item.state)))
            .collect();
        let frame = match &head
        {
            // It has the edge of its card, which is lit up while it is open.
            ListHead::BelowItsCard => card_frame(ui).stroke(egui::Stroke::new(1.0_f32, theme::colors(ui).accent)),
            ListHead::Alone(_) => card_frame(ui),
        };
        frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
            ui.horizontal(|ui| {
                if matches!(head, ListHead::Alone(_))
                {
                    let sign = sign_of_list(ui.ctx(), checklist, group);
                    list_tile(ui, &sign);
                }
                ui.label(theme::strong(ui, group.name.as_str(), theme::SUBTITLE_SIZE));
                let count = group.items.len();
                let listed = if count > group.drawn { format!("{} of {count} listed", group.drawn) } else { format!("{count} listed") };
                ui.label(theme::muted(ui, listed));
                if !group.is_by_distance() && group.can_stand_by_distance()
                {
                    ui.add_space(4.0);
                    let chip = Chip::new("Nearest first", self.completion.nearest_first).icon(Icon::Locate).show(ui);
                    if chip.on_hover_text("Begin every list with what lies nearest to where you saved, and say how far it is").clicked()
                    {
                        action = Some(ChecklistAction::NearestFirst(!self.completion.nearest_first));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if matches!(head, ListHead::BelowItsCard) && icon_button(ui, Icon::Close, "Close this list").clicked()
                    {
                        action = Some(ChecklistAction::Toggle(group.key.clone()));
                    }
                    let mapped = group.category.and_then(|category| return checklist.report.categories.get(category));
                    if let Some(category) = mapped.filter(|category| return checklist.mapped.contains(&category.id) && !group.items.is_empty())
                    {
                        let button = labeled_button(ui, Icon::Map, "Show on the map", Weight::Plain);
                        if button.on_hover_text("Open the map with only this category").clicked()
                        {
                            action = Some(ChecklistAction::ShowCategoryOnMap(category.id.clone()));
                        }
                    }
                    let is_there = |item: &ListedItem| return checklist.mapped.contains(&item.category_id) && item.place.is_some();
                    if let Some(part) = group.on_the_map().filter(|_| return group.items.iter().any(is_there))
                    {
                        let hint = match &part
                        {
                            MapPart::District(_) => "Open the map at this district",
                            MapPart::Person(_) => "Open the map with only what this person gives",
                        };
                        if labeled_button(ui, Icon::Map, "Show on the map", Weight::Plain).on_hover_text(hint).clicked()
                        {
                            action = Some(ChecklistAction::ShowPartOnMap(part));
                        }
                    }
                });
            });
            if let Some(category) = group.category
            {
                action = category_head(ui, checklist, category, &drawn, head).or(action.take());
            }
            if let Some(note) = &group.note
            {
                ui.weak(format!("{note}."));
            }
            if group.items.is_empty()
            {
                if group.note.is_none()
                {
                    ui.weak(nothing_listed(self.completion.filter.where_told(checklist.report.story.is_some())));
                }
                return;
            }
            ui.add_space(4.0);
            let (columns, width) = columns_in(ui.available_width(), ITEM_COLUMN_WIDTH, ITEM_COLUMN_GAP);
            ui.spacing_mut().item_spacing = vec2(ITEM_COLUMN_GAP, 1.0);
            // Of all items, so that a heading counts also those that are not drawn.
            let sections = if group.is_by_distance() { sections_by_distance(&group.items) } else { sections_of(&group.items) };
            let tells_distance = group.is_by_distance() || (self.completion.nearest_first && group.can_stand_by_distance());
            for section in &sections
            {
                if let Some(head) = &section.head
                {
                    section_head(ui, head, section.items.len());
                }
                let told: Vec<&(&ListedItem, Marking<'_>)> = section.items.iter().filter_map(|index| return drawn.get(*index)).collect();
                if told.is_empty()
                {
                    ui.weak("Not drawn here. A search or a filter brings them up, and the export has them all.");
                }
                // Down each column, as a list is read.
                let rows = told.len().div_ceil(columns);
                for row in 0..rows
                {
                    ui.horizontal(|ui| {
                        for (item, marking) in told.iter().skip(row).step_by(rows)
                        {
                            let is_mapped = checklist.mapped.contains(&item.category_id);
                            // What has no place keeps the column free, so that the names stand below each other.
                            let distance = item.distance().and_then(|distance| return distance_in_words(distance, checklist.is_in_metres));
                            let category = checklist.report.categories.iter().position(|category| return category.id == item.category_id);
                            let cell = ItemCell {
                                item,
                                width,
                                is_mapped,
                                look: category.filter(|_| return group.category.is_none()).map(|index| return look_of(checklist, index, &item.category_id)),
                                marking: *marking,
                                is_reason_told: section.is_reason_told,
                                distance: tells_distance.then(|| return distance.unwrap_or_default()),
                            };
                            if let Some(clicked) = cell.show(ui)
                            {
                                action = Some(clicked);
                            }
                        }
                    });
                }
            }
        });
        return action;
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

/// The line over items that can be done at the same time.
fn section_head(ui: &mut egui::Ui, head: &SectionHead, count: usize)
{
    let sign = sign_of_standing(ui, head.when);
    head_line(ui, sign, &head.text, count);
}

/// What stands over the cards of one section, and how many they are.
fn card_section_head(ui: &mut egui::Ui, head: CardHead, count: usize)
{
    let sign = match head
    {
        CardHead::Standing(when) => sign_of_standing(ui, when),
        CardHead::Needed => (Icon::Flag, theme::colors(ui).accent),
        CardHead::Extra => (Icon::Plus, theme::colors(ui).muted),
    };
    head_line(ui, sign, head.text(), count);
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

fn head_line(ui: &mut egui::Ui, (icon, color): (Icon, egui::Color32), text: &str, count: usize)
{
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 7.0;
        icon.show(ui, 14.0, color);
        let count = theme::muted(ui, count.to_string());
        // The count keeps its place behind a reason that is cut off.
        let room = ui.available_width() - 40.0;
        ui.scope(|ui| {
            ui.set_max_width(room);
            ui.add(egui::Label::new(theme::strong(ui, text, theme::SMALL_SIZE)).truncate()).on_hover_text(text);
        });
        ui.label(count);
    });
}

/// What is told about the save beside the list of items: its figures, and the
/// cards.
fn figures(
    ui: &mut egui::Ui,
    checklist: &Checklist,
    page: (PageShape, Narrowed<'_>),
    history: Option<&SaveHistory>,
    kept: (&mut SincePanelState, &mut HistoryPanelState),
) -> Option<ChecklistAction>
{
    ui.spacing_mut().item_spacing.y = CARD_GAP;
    let action = self::summary::summary(ui, checklist, kept.0).map(ChecklistAction::ListRegion);
    return cards(ui, checklist, page, history, kept).or(action);
}

/// What changed since the save before, where the save stands in the story, and the
/// way it came. On a narrow page they are below the list, which is what the page is
/// for.
fn cards(
    ui: &mut egui::Ui,
    checklist: &Checklist,
    (shape, narrowed): (PageShape, Narrowed<'_>),
    history: Option<&SaveHistory>,
    (since, chart): (&mut SincePanelState, &mut HistoryPanelState),
) -> Option<ChecklistAction>
{
    let mut action = None;
    if shape != PageShape::TwoSides
    {
        action = next_card(ui, checklist, narrowed, FEW_KINDS);
    }
    // What was just done is what a player comes to see after a session.
    let action = self::since::since_card(ui, checklist, since, history).or(action);
    let action = self::story_card::story_card(ui, checklist).or(action);
    if shape != PageShape::TwoSides
    {
        self::skills_card::skills_card(ui, checklist);
    }
    // Beside a list with cards at both sides this is the last card of a column with room below it.
    chart.is_open = chart.chosen.unwrap_or(shape == PageShape::TwoSides);
    self::history_chart::progress_over_saves(ui, chart, since, checklist, history);
    return action;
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

/// Draw the lines this tab shares with others. One that is wider than the
/// window is cut off there, and does not widen everything below it.
fn kept_in_width(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui))
{
    let mut lines = ui.new_child(UiBuilder::new().max_rect(ui.available_rect_before_wrap()));
    draw(&mut lines);
    let height = lines.min_rect().height();
    ui.allocate_space(vec2(ui.available_width(), height));
}

/// What stands above the items of one category.
fn category_head(
    ui: &mut egui::Ui,
    checklist: &Checklist,
    category: usize,
    listed: &[(&ListedItem, Marking<'_>)],
    head: ListHead<'_>,
) -> Option<ChecklistAction>
{
    let report = checklist.report.categories.get(category)?;
    if let Some(reason) = &report.unknown_reason
    {
        ui.weak(format!("Not listed one by one: {reason}."));
    }
    if let Some(reason) = &report.not_counted
    {
        ui.horizontal(|ui| {
            Icon::Warning.show(ui, 15.0, theme::colors(ui).warning);
            ui.label(theme::muted(ui, as_sentence(reason)));
        });
    }
    if let Some(list) = checklist.report.story.as_ref().and_then(|story| return story.shopping_list(&report.id))
    {
        ui.label(theme::muted(ui, as_sentence(&list.in_words())));
    }
    if listed.is_empty()
    {
        return None;
    }
    let is_mapped = checklist.mapped.contains(&report.id);
    let can_mark = listed.iter().any(|(_, marking)| return matches!(marking, Marking::InSave { .. }));
    let explains = match head
    {
        ListHead::BelowItsCard => true,
        ListHead::Alone(explained) => explained.is_new(is_mapped, can_mark),
    };
    let offers = [("Mark all done", true), ("Mark all not done", false)].map(|(text, done)| return (text, done, items_to_mark(listed, done)));
    if !explains && offers.iter().all(|(_, _, items)| return items.is_empty())
    {
        return None;
    }
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        if explains
        {
            ui.weak(match (is_mapped, can_mark)
            {
                (true, true) => "Click a name to see it on the map, or its box to mark it in the save.",
                (false, true) => "Click a box to mark the item in the save.",
                (true, false) => "Click a name to see it on the map. A box says why it cannot be marked in the save.",
                (false, false) => "A box says why the item cannot be marked in the save.",
            });
        }
        for (text, done, items) in offers
        {
            let reach = match items.len()
            {
                0 => continue,
                1 => "The 1 item listed here that this would change".to_string(),
                count => format!("The {count} items listed here that this would change"),
            };
            if ui.small_button(text).on_hover_text(reach).clicked()
            {
                action = Some(ChecklistAction::WantAll { items, done });
            }
        }
    });
    return action;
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
        found => format!("{found} items are found, and none of them is {kind}."),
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
        let asked = |filter: ChecklistFilter, is_searching: bool| return Asked { filter, is_searching, found: 10 };
        for filter in [ChecklistFilter::Ending, ChecklistFilter::Missed]
        {
            assert!(!asked(filter, false).has_cards(4), "{filter:?}");
        }
        for filter in [ChecklistFilter::ToDo, ChecklistFilter::Now, ChecklistFilter::All, ChecklistFilter::Done]
        {
            assert!(asked(filter, false).has_cards(4), "{filter:?} can be much");
            assert!(!asked(filter, false).has_cards(1), "a single group can not be closed");
            assert!(!asked(filter, true).has_cards(4), "a search under {filter:?}");
        }
        let is_picked = |filter: ChecklistFilter| return asked(filter, false).is_picked();
        assert!(is_picked(ChecklistFilter::Now) && is_picked(ChecklistFilter::Done), "a card with nothing of it only stands in the way");
        assert!(!is_picked(ChecklistFilter::ToDo) && !is_picked(ChecklistFilter::All));
    }

    #[test]
    fn lists_without_cards_explain_a_click_once()
    {
        let mut explained = Explained::default();
        let lists = [(false, true), (true, true), (true, true), (false, true), (true, false), (false, false)];
        let told = lists.map(|(is_mapped, can_mark)| return explained.is_new(is_mapped, can_mark));
        assert_eq!(told, [true, true, false, false, true, false], "the names, the boxes, and why a box does nothing");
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
                category: Some(0),
                kinds: Vec::new(),
                listed_kinds: Vec::new(),
                items,
                drawn: usize::MAX,
                note: None,
            };
        };
        let pier = || return Some(KnownPlace { area: None, region: None, distance: None });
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
