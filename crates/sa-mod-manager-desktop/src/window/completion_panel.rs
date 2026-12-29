//! The Completion panel's state: the checklist read from the chosen save, the
//! view filters, and manual marks for items the save does not record, kept
//! apart from save-derived state.

use eframe::egui;
use super::{BTreeMap, BTreeSet, PathBuf};
use super::game_icons::IconSource;
use super::panel_load::PanelLoad;
use super::play_sessions::PlaySessions;
use super::save_history::HistoryPanelState;
use super::save_marks::SaveMarks;
use super::save_since::SincePanelState;
use super::save_source::{OpenedSave, SaveLabel, SaveRequest, SaveSource};
use super::venue_goods::VenueGoods;
use crate::capabilities::package_store::platform_packages;
pub(crate) use crate::capabilities::progress::KnownPlace;
use crate::capabilities::progress::{
    BesideSave, Gains, ManualMarks, PlacedItems, ProgressReport, SaveChecklist, SaveToCheck, load_checklist, unmarkable_items,
};
use crate::capabilities::save_sheet::{ToldValue, sheet_of_package};
use crate::capabilities::world_map::{ChecklistPlaces, ChecklistPlacesRequest, PlayerPlace};
use crate::capabilities::world_map::model::load_map_layout;
use crate::capabilities::world_map::useful_places::UsefulPlacesSpec;
use crate::workspace::save_editing::route::unread_save_error;
use crate::workspace::{SaveReading, other_installs_with};
use crate::views::KeptLists;
use std::path::Path;
use std::sync::Arc;

/// One save's checklist, with what is needed to evaluate it again after a mark.
pub(crate) struct Checklist
{
    pub(crate) save: SaveLabel,
    pub(crate) report: ProgressReport,
    /// What the items that are left are worth in the game's own percentage.
    pub(crate) gains: Gains,
    /// The report counts marks of the user that no save holds.
    pub(crate) has_own_marks: bool,
    /// How the running game stands beside its save, when the checklist counts along with it.
    pub(crate) beside: Option<BesideSave>,
    /// The categories whose items the package also puts on its map.
    pub(crate) mapped: BTreeSet<String>,
    /// Where the things are to be had that have no place of their own there.
    pub(crate) venues: VenueGoods,
    /// The sign that the package's map gives a category.
    pub(crate) symbols: BTreeMap<String, String>,
    /// The icons that the game itself has for them.
    pub(crate) icons: Option<Arc<IconSource>>,
    /// The package says how fast its world is crossed, so a length is in metres.
    pub(crate) is_in_metres: bool,
    /// The world of the game can be seen in three dimensions.
    pub(crate) has_world: bool,
    pub(crate) data: SaveChecklist,
    /// Why an item cannot be marked in the save; one that is missing here can.
    pub(crate) unmarkable: BTreeMap<(String, String), String>,
    /// Where each item is, category by category, once the game's files were read.
    pub(crate) places: Vec<Vec<Option<KnownPlace>>>,
    pub(crate) players: Vec<PlayerPlace>,
    /// What the save editor shows first, by its name.
    pub(crate) named_values: Vec<ToldValue>,
    /// What was made of all this for the page. Whoever changes something above forgets it.
    pub(crate) kept: KeptLists,
}

/// What distances from these players count from, in words.
pub(crate) fn from_where(players: &[PlayerPlace]) -> &'static str
{
    return if players.iter().any(|player| return player.is_live) { "where you are" }
        else if players.iter().all(|player| return player.is_start) { "where the game goes on" }
        else { "where you saved" };
}

fn from_whom(players: &[PlayerPlace]) -> &'static str
{
    let is_one_of_several = players.len() > 1 && !players.iter().any(|player| return player.is_live);
    return if is_one_of_several { "a character who can do it" } else { from_where(players) };
}

impl Checklist
{
    /// Read the requested save against the loaded packages' checklists.
    pub(crate) fn read(request: &SaveRequest, marks: &ManualMarks) -> Result<Self, String>
    {
        let opened = request.read()?;
        let codec_root = crate::workspace::active_environment_root(&request.install_root);
        let beside = |name: &str| return opened.read_beside(name);
        let save = SaveToCheck { path: &opened.label.path, bytes: &opened.bytes, beside: &beside };
        let loaded = load_checklist(&save, &codec_root).map_err(|err| return err.to_string())?;
        let Some(mut data) = loaded else
        {
            return Err(no_package_reads(&opened));
        };
        if let Some(counts) = request.counts()
        {
            data.count_along(counts);
        }
        let report = data.report(marks);
        let beside = data.beside_save(&report, marks);
        let has_own_marks = has_own_marks(&data, &report, marks);
        let on_map = data
            .annotated
            .package
            .as_ref()
            .map(|package| return OnMap::of(&package.id, &request.install_root, &codec_root))
            .unwrap_or_default();
        let unmarkable = unmarkable_items(&data.progress, &data.annotated);
        // Without the names of the package only the search is poorer.
        let sheet = data.annotated.package.as_ref().and_then(|package| return sheet_of_package(&package.id).ok().flatten());
        let named_values = sheet.map(|sheet| return sheet.told_in(&data.annotated)).unwrap_or_default();
        return Ok(Self {
            save: opened.label.with_doubt(report.save_doubt),
            gains: data.progress.gains(&report),
            report,
            has_own_marks,
            beside,
            mapped: on_map.categories,
            venues: VenueGoods::of(&on_map.useful_places, &data.progress),
            symbols: on_map.symbols,
            icons: on_map.icons,
            is_in_metres: on_map.is_in_metres,
            has_world: on_map.has_world,
            data,
            unmarkable,
            places: Vec::new(),
            players: Vec::new(),
            named_values,
            kept: KeptLists::default(),
        });
    }

    /// Whether the map can show where this is: at a place of its own, or where it is sold.
    pub(crate) fn is_on_map(&self, category: &str, item: &str) -> bool
    {
        return self.mapped.contains(category) || self.venues.place_for(category, item).is_some();
    }

    /// Put the items where the game's files say they are.
    fn take_places(&mut self, places: &ChecklistPlaces, live: Option<[f64; 2]>)
    {
        let placed = PlacedItems::of(places, &self.data.progress, &self.data.annotated, live);
        (self.places, self.players) = (placed.places, placed.players);
        self.kept = KeptLists::default();
        self.venues.take_nearest(places.nearest_venues(&self.players), self.is_in_metres);
    }

    /// What its distances count from, in words. Of several characters it is the
    /// nearest one who can do the item, wherever the game was saved.
    pub(crate) fn from_where(&self) -> &'static str
    {
        return from_whom(&self.players);
    }

    /// The game's own icon for a category.
    pub(crate) fn icon_of(&self, category: &str) -> Option<&str>
    {
        return self.icons.as_ref()?.of_category(category);
    }

    /// The same for one item, which may have the icon of the one who gives it.
    pub(crate) fn icon_of_item(&self, category: &str, item: &str) -> Option<&str>
    {
        let person = self.report.story.as_ref().and_then(|story| return story.giver_of(category, item));
        return self.icons.as_ref()?.of_item(category, item, person);
    }

    /// Whether the items of a category of the report are told apart by their icons, as missions
    /// are by the one who gives them.
    pub(crate) fn has_icons_by_item(&self, category: usize) -> bool
    {
        let id = self.report.categories.get(category).map(|category| return category.id.as_str());
        let Some(known) = self.data.progress.categories.iter().find(|known| return id == Some(known.id.as_str())) else
        {
            return false;
        };
        let mut icons = known.items.iter().map(|item| return self.icon_of_item(&known.id, &item.id));
        let first = icons.next();
        return icons.any(|icon| return Some(icon) != first);
    }

    pub(crate) fn place(&self, category: usize, item: usize) -> Option<&KnownPlace>
    {
        return self.places.get(category)?.get(item)?.as_ref();
    }

    /// Which items' places these are: another package or game lists others.
    fn places_key(&self) -> PlacesKey
    {
        return PlacesKey {
            package: self.report.package.as_ref().map(|package| return package.content_identity.clone()),
            categories: self.data.progress.categories.iter().map(|category| return category.id.clone()).collect(),
        };
    }

    fn evaluate_again(&mut self, marks: &ManualMarks)
    {
        self.report = self.data.report(marks);
        self.gains = self.data.progress.gains(&self.report);
        self.has_own_marks = has_own_marks(&self.data, &self.report, marks);
        self.beside = self.data.beside_save(&self.report, marks);
        self.kept = KeptLists::default();
    }

    /// What the save itself says, to be held against other saves.
    pub(super) fn reading(&self) -> SaveReading
    {
        if self.has_own_marks || self.data.counts_along()
        {
            return SaveReading::of_shown(&self.data, &self.data.report_of_save(&ManualMarks::default()));
        }
        return SaveReading::of_shown(&self.data, &self.report);
    }
}

/// Whether the user's own marks change what the save alone says.
fn has_own_marks(data: &SaveChecklist, report: &ProgressReport, marks: &ManualMarks) -> bool
{
    if marks.is_empty()
    {
        return false;
    }
    let unmarked = data.report(&ManualMarks::default());
    let both = report.categories.iter().zip(&unmarked.categories);
    return both.into_iter().any(|(marked, unmarked)| return marked.item_states != unmarked.item_states);
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PlacesKey
{
    package: Option<String>,
    categories: Vec<String>,
}

/// The refusal for a save no loaded package knows, or that is only a part of one.
pub(crate) fn no_package_reads(save: &OpenedSave) -> String
{
    return unread_save_error(&save.label.path, save.bytes.len(), None).to_string();
}

/// What the map of one loaded package and the user's own map file say of the
/// checklist; nothing when the package has no map.
#[derive(Debug, Default)]
struct OnMap
{
    categories: BTreeSet<String>,
    useful_places: Vec<UsefulPlacesSpec>,
    symbols: BTreeMap<String, String>,
    icons: Option<Arc<IconSource>>,
    is_in_metres: bool,
    has_world: bool,
}

impl OnMap
{
    fn of(package_id: &str, install_root: &Path, files_root: &Path) -> Self
    {
        let Ok(layout) = load_map_layout(package_id, install_root, &|file| return other_installs_with(install_root, file)) else
        {
            return Self::default();
        };
        return Self {
            is_in_metres: layout.routes.is_in_metres,
            has_world: layout.satellite.is_some(),
            icons: IconSource::of(package_id, files_root, layout.icons.as_ref()),
            categories: layout.layers.into_iter().map(|layer| return layer.category).collect(),
            useful_places: layout.useful_places,
            symbols: layout.symbols,
        };
    }
}

/// One data file of a loaded package, when it has it.
pub(crate) fn package_file(package_id: &str, name: &str) -> Option<PathBuf>
{
    let packages = platform_packages()?;
    let record = packages.records().iter().find(|record| return record.id == package_id)?;
    let path = record.directory.join(name);
    return path.is_file().then_some(path);
}

/// Which items the checklist lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ChecklistFilter
{
    /// Everything that is not done yet, unknown items included.
    #[default]
    ToDo,
    /// What is left and can be done at this point of the story.
    Now,
    /// What can be done now and no longer later in the story.
    Ending,
    /// What can no longer be done.
    Missed,
    All,
    Done,
}

impl ChecklistFilter
{
    /// The filter for a checklist that may say nothing about the story.
    pub(crate) fn where_told(self, has_story: bool) -> Self
    {
        return match self
        {
            _ if self.is_told_by_the_story() && !has_story => Self::ToDo,
            _ => self,
        };
    }

    /// Whether only a checklist with a story can be filtered this way.
    pub(crate) fn is_told_by_the_story(self) -> bool
    {
        return matches!(self, Self::Now | Self::Ending | Self::Missed);
    }
}

/// Which of the checklist's cards stand first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CardOrder
{
    /// As the package has them.
    #[default]
    Game,
    /// The most that can be done now.
    MostNow,
    /// The nearest to complete.
    NearlyDone,
    /// What lies nearest to where the player is.
    Nearest,
    /// What is left to gain of the game's own percentage.
    MostToGain,
    Name,
}

impl CardOrder
{
    pub(crate) const ALL: [Self; 6] = [Self::Game, Self::MostNow, Self::MostToGain, Self::NearlyDone, Self::Nearest, Self::Name];

    /// Its name in the file of the preferences.
    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            Self::Game => "",
            Self::MostNow => "most-now",
            Self::NearlyDone => "nearly-done",
            Self::Nearest => "nearest",
            Self::MostToGain => "most-to-gain",
            Self::Name => "name",
        };
    }

    /// The order of that name, or the usual one.
    pub(crate) fn from_id(id: &str) -> Self
    {
        return Self::ALL.into_iter().find(|order| return order.id() == id).unwrap_or_default();
    }
}

/// How the checklist's items are put together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ChecklistGrouping
{
    #[default]
    Category,
    /// What is done in each city or county, category by category.
    Region,
    /// By the district they are in.
    Area,
    /// One list, starting from where the player is.
    Nearest,
    /// By the part of the story in which they can first be done.
    Story,
    /// By who gives them.
    Person,
}

#[derive(Default)]
pub(crate) struct CompletionPanelState
{
    pub(crate) checklist: Option<Checklist>,
    pub(crate) error: Option<String>,
    pub(crate) marks: ManualMarks,
    /// The game folder the marks are kept in, once one is open.
    marks_home: Option<PathBuf>,
    /// Why the marks kept there cannot be read. New ones do not replace them.
    marks_problem: Option<String>,
    pub(crate) search: String,
    pub(crate) filter: ChecklistFilter,
    pub(crate) grouping: ChecklistGrouping,
    /// List only what the game's own 100% needs, where the package says that.
    pub(crate) counted_only: bool,
    /// Which cards stand first.
    pub(crate) order: CardOrder,
    /// The lists begin with what lies nearest to where the player is.
    pub(crate) nearest_first: bool,
    /// What only has a number stands below each other by name, and not on a board.
    pub(crate) numbers_listed: bool,
    /// The categories the player goes for. They stand before the others.
    pub(crate) goals: BTreeSet<String>,
    /// List only what lies in this city or county.
    pub(crate) region: Option<String>,
    /// List only what this one of the characters can do.
    pub(crate) character: Option<String>,
    pub(crate) save_marks: SaveMarks,
    pub(crate) since: SincePanelState,
    pub(crate) history: HistoryPanelState,
    pub(crate) sessions: PlaySessions,
    places: Option<(PlacesKey, ChecklistPlaces)>,
    places_load: PanelLoad<(PlacesKey, ChecklistPlaces)>,
    /// Where the player is in the running game.
    stand: Option<[f64; 2]>,
    /// What the running read of places is for, or the last one was.
    places_asked: Option<PlacesKey>,
    /// The categories whose items are listed.
    pub(crate) expanded: BTreeSet<String>,
    /// The cities and counties whose districts are folded away.
    pub(crate) folded: BTreeSet<String>,
    /// The one that was opened last, until its list was brought into view.
    pub(crate) just_opened: Option<String>,
    /// The place the pointer is on, on the map beside a list: its row is lit.
    pub(crate) lit_place: Option<super::MarkerKey>,
    load: PanelLoad<Checklist>,
    /// How many reads of a save have ended.
    pub(crate) reads: u64,
    /// An item was marked while a read runs that does not know of it.
    is_read_behind_marks: bool,
}

impl CompletionPanelState
{
    /// Take a finished read and start the next one when the save source moved on.
    pub(crate) fn follow(&mut self, context: &egui::Context, source: &SaveSource, install_root: &Path)
    {
        if let Some(result) = self.load.take_finished()
        {
            self.show(result);
        }
        let request = source.request(install_root);
        let marks = self.marks.clone();
        let was_running = self.load.is_running();
        self.load
            .start_if_behind(context, source.revision(), move || return Checklist::read(&request, &marks));
        if !was_running
        {
            self.is_read_behind_marks = false;
        }
        self.follow_places(context, install_root);
        let request = source.request(install_root);
        // Both are about the save as it is now: a read of it that runs comes first.
        let checklist = self.checklist.as_ref().filter(|_| return !self.load.is_running());
        self.since.follow(context, checklist, &request, source.revision());
        self.history.follow(context, checklist, &request, source.revision());
    }

    /// Read where the items are once per game: it takes the game's own files,
    /// and the checklist does not wait for them.
    fn follow_places(&mut self, context: &egui::Context, install_root: &Path)
    {
        if let Some(result) = self.places_load.take_finished()
        {
            // A game without a map has no places; the checklist is whole without.
            self.places = result.ok();
            self.place_items();
        }
        let Some(checklist) = &self.checklist else
        {
            return;
        };
        let key = checklist.places_key();
        if self.places_asked.as_ref() == Some(&key) || checklist.mapped.is_empty()
        {
            return;
        }
        self.places_asked = Some(key.clone());
        self.places_load.abandon();
        let package_id = checklist.report.package.as_ref().map(|package| return package.id.clone()).unwrap_or_default();
        let (progress, report) = (checklist.data.progress.clone(), checklist.report.clone());
        let annotated = checklist.data.annotated.clone();
        let install_root = install_root.to_path_buf();
        self.places_load.start_if_behind(context, 0, move || {
            let places = ChecklistPlaces::load(&ChecklistPlacesRequest {
                package_id: &package_id,
                progress: &progress,
                report: &report,
                annotated: &annotated,
                game_root: &install_root,
                other_installs: &|file| return other_installs_with(&install_root, file),
                install_root: &crate::workspace::active_environment_root(&install_root),
            });
            return places.map(|places| return (key, places)).map_err(|err| return err.to_string());
        });
    }

    fn place_items(&mut self)
    {
        if let (Some(checklist), Some((key, places))) = (&mut self.checklist, &self.places)
            && checklist.places_key() == *key
        {
            checklist.take_places(places, self.stand);
        }
    }

    /// Whether distances count from the running game at this moment.
    pub(crate) fn is_counted_live(&self) -> bool
    {
        return self.stand.is_some();
    }

    /// Count the distances from this place of the running game, or from where the save
    /// goes on.
    pub(crate) fn stand_at(&mut self, stand: Option<[f64; 2]>)
    {
        if self.stand != stand
        {
            self.stand = stand;
            self.place_items();
        }
    }

    pub(crate) fn is_placing(&self) -> bool
    {
        return self.places_load.is_running();
    }

    pub(crate) fn is_loading(&self) -> bool
    {
        return self.load.is_running();
    }

    /// Show what a read returned. A refused save shows no figures at all:
    /// those on screen would belong to an older one.
    pub(crate) fn show(&mut self, result: Result<Checklist, String>)
    {
        self.reads = self.reads.wrapping_add(1);
        match result
        {
            Ok(mut checklist) =>
            {
                if self.is_read_behind_marks
                {
                    checklist.evaluate_again(&self.marks);
                }
                self.save_marks.follow(&checklist.save, &checklist.data.progress, &checklist.report);
                self.checklist = Some(checklist);
                self.error = None;
                self.place_items();
            }
            Err(message) =>
            {
                self.checklist = None;
                self.error = Some(message);
            }
        }
    }

    /// List everything `filter` lets through, with nothing else that hides a part of it.
    pub(crate) fn list_all_of(&mut self, filter: ChecklistFilter, grouping: ChecklistGrouping)
    {
        (self.filter, self.grouping) = (filter, grouping);
        self.search.clear();
        (self.region, self.character) = (None, None);
        self.counted_only = false;
    }

    /// Open one category, and no other, on what is left of it.
    pub(crate) fn list_category(&mut self, category: String)
    {
        self.list_categories(vec![category]);
    }

    /// Open these categories, and no other, on what is left of them. The first
    /// is brought in sight.
    pub(crate) fn list_categories(&mut self, categories: Vec<String>)
    {
        self.list_all_of(ChecklistFilter::ToDo, ChecklistGrouping::Category);
        self.just_opened = categories.first().cloned();
        self.expanded = categories.into_iter().collect();
    }

    /// Show more of the list: the regions that are folded away, or else what is in
    /// each of its groups.
    pub(crate) fn open_more(&mut self, groups: Vec<String>, regions: &[String])
    {
        let folded = self.folded.len();
        self.folded.retain(|region| return !regions.contains(region));
        if self.folded.len() == folded
        {
            self.expanded.extend(groups);
        }
    }

    /// Show less of it: no items, or else no districts either.
    pub(crate) fn close_more(&mut self, groups: &[String], regions: Vec<String>)
    {
        if regions.is_empty() || groups.iter().any(|group| return self.expanded.contains(group))
        {
            self.expanded.clear();
            return;
        }
        self.folded.extend(regions);
    }

    /// Fold the districts of a region away, or show them again.
    pub(crate) fn turn_region(&mut self, region: String)
    {
        if !self.folded.remove(&region)
        {
            self.folded.insert(region);
        }
    }

    /// Go for a category, or no longer.
    pub(crate) fn turn_goal(&mut self, category: String)
    {
        if !self.goals.remove(&category)
        {
            self.goals.insert(category);
        }
    }

    /// Drop everything read for the previous game and take up this one's marks.
    pub(crate) fn open_game(&mut self, game_root: &Path)
    {
        self.load.abandon();
        self.checklist = None;
        self.error = None;
        self.expanded.clear();
        self.folded.clear();
        self.goals.clear();
        self.just_opened = None;
        self.search.clear();
        self.save_marks = SaveMarks::default();
        self.since = SincePanelState::default();
        self.history.forget();
        self.places = None;
        self.places_asked = None;
        self.stand = None;
        self.places_load.abandon();
        self.marks_home = game_root.is_dir().then(|| return game_root.to_path_buf());
        (self.marks, self.marks_problem) = match ManualMarks::load(game_root)
        {
            Ok(marks) => (marks, None),
            Err(err) => (ManualMarks::default(), Some(err.to_string())),
        };
    }

    /// Mark an item by hand, or take the mark off it with `None`. That counts at
    /// once; the error says why it will be gone when the window closes.
    pub(crate) fn mark(&mut self, category: &str, item: &str, done: impl Into<Option<bool>>) -> Result<(), String>
    {
        let done = done.into();
        put_mark(&mut self.marks, category, item, done);
        let kept = match (&self.marks_problem, &self.marks_home)
        {
            (Some(reason), _) => Err(reason.clone()),
            (None, Some(game_root)) => keep_mark(game_root, category, item, done).map(|marks| self.marks = marks),
            (None, None) => Err("no game folder is open".to_string()),
        };
        self.is_read_behind_marks = self.load.is_running();
        if let Some(checklist) = &mut self.checklist
        {
            checklist.evaluate_again(&self.marks);
        }
        return kept.map_err(|reason| return format!("This mark is gone when the window closes: {reason}"));
    }
}

fn put_mark(marks: &mut ManualMarks, category: &str, item: &str, done: Option<bool>)
{
    match done
    {
        Some(done) => marks.mark(category, item, done),
        None => marks.clear(category, item),
    }
}

/// Add a mark to the ones on disk and return them all. Another window on the
/// same game can have added some since they were read.
fn keep_mark(game_root: &Path, category: &str, item: &str, done: Option<bool>) -> Result<ManualMarks, String>
{
    let mut marks = ManualMarks::load(game_root).map_err(|err| return err.to_string())?;
    put_mark(&mut marks, category, item, done);
    marks.store(game_root).map_err(|err| return err.to_string())?;
    return Ok(marks);
}

/// The package fixture's checklist, read the way the panel's worker does.
#[cfg(test)]
pub(crate) fn fixture_checklist(marks: &ManualMarks) -> Checklist
{
    let save = crate::test_support::repository_root()
        .join("packages")
        .join("gta-sa")
        .join("fixtures")
        .join("progress_fixture.b");
    let mut source = SaveSource::default();
    source.pick(save);
    let request = source.request(Path::new("X:/no-such-game"));
    return Checklist::read(&request, marks).expect("the package fixture has a checklist");
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::fs;

    #[test]
    fn distances_count_from_the_player_or_from_one_of_several_characters()
    {
        let player = |is_live: bool| {
            return PlayerPlace { name: None, world: [0.0, 0.0], area: None, is_start: false, is_home: false, is_played: true, is_live };
        };
        assert_eq!(from_whom(&[player(false)]), "where you saved");
        assert_eq!(from_whom(&[player(false), player(false)]), "a character who can do it");
        assert_eq!(from_whom(&[player(true), player(false)]), "where you are");
    }

    #[test]
    fn two_windows_on_one_game_keep_the_marks_of_both()
    {
        let root = crate::test_support::test_fixture_root("completion-panel-two-windows");
        let (mut one, mut other) = (CompletionPanelState::default(), CompletionPanelState::default());
        one.open_game(&root);
        other.open_game(&root);
        one.mark("bridges", "bridge-01", true).expect("kept");
        other.mark("bridges", "bridge-02", true).expect("kept");
        one.mark("bridges", "bridge-03", false).expect("kept");
        let kept = ManualMarks::load(&root).expect("they read back");
        let states = ["bridge-01", "bridge-02", "bridge-03"].map(|item| return kept.get("bridges", item));
        assert_eq!(states, [Some(true), Some(true), Some(false)]);
        assert_eq!(one.marks, kept, "a window shows what the file has");
        one.mark("bridges", "bridge-02", None).expect("kept");
        assert_eq!(ManualMarks::load(&root).expect("they read back").get("bridges", "bridge-02"), None, "a mark can be taken off again");
        fs::remove_dir_all(&root).expect("remove the fixture");
    }

    #[test]
    fn an_order_of_the_cards_is_kept_by_its_name()
    {
        for order in CardOrder::ALL
        {
            assert_eq!(CardOrder::from_id(order.id()), order);
        }
        assert_eq!(CardOrder::from_id("by-weight"), CardOrder::Game, "an order of a later program");
    }

    #[test]
    fn a_category_that_is_asked_for_is_listed_whole_and_alone()
    {
        let mut panel = CompletionPanelState {
            search: "barn".to_string(),
            region: Some("Las Venturas".to_string()),
            counted_only: true,
            filter: ChecklistFilter::Done,
            grouping: ChecklistGrouping::Nearest,
            ..CompletionPanelState::default()
        };
        panel.expanded.insert("schools".to_string());
        panel.list_category("tags".to_string());
        assert_eq!((panel.filter, panel.grouping), (ChecklistFilter::ToDo, ChecklistGrouping::Category));
        assert!(panel.search.is_empty() && panel.region.is_none() && !panel.counted_only, "nothing else hides a part of it");
        assert_eq!(panel.expanded.iter().collect::<Vec<_>>(), ["tags"]);
        assert_eq!(panel.just_opened.as_deref(), Some("tags"), "the list brings it into view");
    }

    #[test]
    fn a_list_is_closed_and_opened_in_two_steps_where_it_has_regions()
    {
        let names = |names: &[&str]| return names.iter().map(|name| return (*name).to_string()).collect::<Vec<_>>();
        let (groups, regions) = (names(&["area:Docks", "area:Pier"]), names(&["Harbour", "Old Town"]));
        let mut panel = CompletionPanelState::default();
        panel.open_more(groups.clone(), &regions);
        assert_eq!(panel.expanded.len(), 2, "every region is shown already");
        panel.close_more(&groups, regions.clone());
        assert!(panel.expanded.is_empty() && panel.folded.is_empty());
        panel.close_more(&groups, regions.clone());
        assert_eq!(panel.folded.len(), 2);
        panel.turn_region("Harbour".to_string());
        assert_eq!(panel.folded.iter().collect::<Vec<_>>(), ["Old Town"]);
        panel.open_more(groups.clone(), &regions);
        assert!(panel.expanded.is_empty() && panel.folded.is_empty(), "first the regions");
        panel.open_more(groups.clone(), &[]);
        panel.close_more(&groups, Vec::new());
        panel.close_more(&groups, Vec::new());
        assert!(panel.expanded.is_empty() && panel.folded.is_empty(), "without regions there is one step");
    }

    #[test]
    fn a_save_is_compared_only_when_it_was_read()
    {
        let root = crate::test_support::test_fixture_root("completion-panel-overwritten");
        let save = root.join("GTASAsf1.b");
        let sample = crate::test_support::repository_root().join("packages/gta-sa/fixtures/progress_fixture.b");
        fs::copy(sample, &save).expect("copy the sample save");
        let context = egui::Context::default();
        let (mut panel, mut source) = (CompletionPanelState::default(), SaveSource::default());
        source.pick(save);
        let follow = |panel: &mut CompletionPanelState, source: &SaveSource| panel.follow(&context, source, &root);
        let wait = |panel: &mut CompletionPanelState, source: &SaveSource| {
            let until = std::time::Instant::now().checked_add(std::time::Duration::from_secs(180)).expect("a time");
            while panel.load.is_running() || panel.since.is_loading()
            {
                assert!(std::time::Instant::now() < until, "the panel does not come to rest");
                std::thread::sleep(std::time::Duration::from_millis(5)); // flakiness: allow: it waits for a reader's thread, for three minutes at most
                follow(panel, source);
            }
        };
        follow(&mut panel, &source);
        wait(&mut panel, &source);
        assert!(panel.checklist.is_some(), "the save was read");

        // The game saves over it: what is on screen is still the save before.
        source.read_again();
        follow(&mut panel, &source);
        assert!(panel.load.is_running());
        assert!(!panel.since.is_loading(), "nothing is compared with what was read before");
        while panel.load.is_running()
        {
            std::thread::sleep(std::time::Duration::from_millis(5)); // flakiness: allow: it waits for a reader's thread
            follow(&mut panel, &source);
        }
        assert!(panel.since.is_loading(), "the save that was read now is compared");
        wait(&mut panel, &source);
        fs::remove_dir_all(&root).expect("remove the fixture");
    }

    #[test]
    fn the_checklist_shows_the_package_fixtures_figures()
    {
        let checklist = fixture_checklist(&ManualMarks::default());
        assert!(checklist.report.game_percent.is_some());
        assert_eq!(checklist.report.categories.len(), checklist.data.progress.categories.len());
        let tags = checklist
            .report
            .categories
            .iter()
            .find(|category| return category.id == "tags")
            .expect("the fixture's package lists tags");
        assert_eq!(tags.total, 100);
        assert_eq!(tags.done, 3);
        assert!(checklist.mapped.contains("tags"), "the package maps its tags: {:?}", checklist.mapped);
        assert!(checklist.save.origin.contains("picked"));
    }

    #[test]
    fn a_picked_save_is_read_with_the_file_beside_it()
    {
        let folder = crate::test_support::test_fixture_root("panel-companion");
        fs::create_dir_all(&folder).expect("folder");
        let fixtures = crate::test_support::repository_root()
            .join("packages")
            .join("saints-row-2")
            .join("fixtures");
        let save = folder.join("progress_fixture.bbsave");
        fs::copy(fixtures.join("progress_fixture.bbsave"), &save).expect("copy the save");
        let mut source = SaveSource::default();
        source.pick(save);
        let request = source.request(Path::new("X:/no-such-game"));
        let opened = request.read().expect("the save opens");
        let beside = |name: &str| return opened.read_beside(name).expect("read");
        assert_eq!(beside("profile.dat"), None);
        fs::write(folder.join("profile.dat"), b"levels").expect("write the companion");
        assert_eq!(beside("profile.dat").as_deref(), Some(b"levels".as_slice()));
        fs::remove_dir_all(&folder).expect("clean up");
    }

    #[test]
    fn a_refused_save_leaves_no_older_figures_on_screen()
    {
        let mut panel = CompletionPanelState::default();
        panel.show(Ok(fixture_checklist(&ManualMarks::default())));
        assert!(panel.checklist.is_some());
        panel.show(Err("refused".to_string()));
        assert!(panel.checklist.is_none());
        assert_eq!(panel.error.as_deref(), Some("refused"));
    }

    #[test]
    fn hand_marks_are_still_there_when_the_game_is_opened_again()
    {
        let game = std::env::temp_dir().join(format!("sa-mod-manager-hand-marks-{}", std::process::id()));
        fs::create_dir_all(&game).expect("create the game folder");
        let mut panel = CompletionPanelState::default();
        assert!(panel.mark("bridges", "bridge-01", true).is_err(), "no game is open yet");
        panel.open_game(&game);
        assert_eq!(panel.marks.get("bridges", "bridge-01"), None, "each game has its own marks");
        panel.mark("bridges", "bridge-02", true).expect("the mark is kept");

        let mut again = CompletionPanelState::default();
        again.open_game(&game);
        assert_eq!(again.marks.get("bridges", "bridge-02"), Some(true));
        fs::remove_dir_all(&game).expect("remove the game folder");
    }

    /// The Saints Row 2 fixture without the file the game keeps beside it, so
    /// some items are unknown.
    fn checklist_with_unknown_items(marks: &ManualMarks) -> Checklist
    {
        let folder = crate::test_support::test_fixture_root("panel-unknown-items");
        fs::create_dir_all(&folder).expect("folder");
        let save = folder.join("progress_fixture.bbsave");
        fs::copy(
            crate::test_support::repository_root().join("packages/saints-row-2/fixtures/progress_fixture.bbsave"),
            &save,
        )
        .expect("copy the save");
        let mut source = SaveSource::default();
        source.pick(save);
        let checklist = Checklist::read(&source.request(Path::new("X:/no-such-game")), marks);
        fs::remove_dir_all(&folder).expect("clean up");
        return checklist.expect("the fixture has a checklist");
    }

    fn state_of(checklist: &Checklist, category: usize, item: usize) -> Option<bool>
    {
        return *checklist.report.categories.get(category)?.item_states.get(item)?;
    }

    #[test]
    fn a_mark_made_while_a_save_is_read_still_counts_after_it()
    {
        let context = egui::Context::default();
        let read = checklist_with_unknown_items(&ManualMarks::default());
        let (category, item) = read
            .report
            .categories
            .iter()
            .enumerate()
            .find_map(|(index, report)| {
                return report.item_states.iter().position(Option::is_none).map(|item| return (index, item));
            })
            .expect("an item the save does not record");
        let definition = read.data.progress.categories.get(category).expect("its category");
        let (category_id, item_id) = (definition.id.clone(), definition.items.get(item).expect("the item").id.clone());

        let mut panel = CompletionPanelState::default();
        panel.load.start_if_behind(&context, 1, move || return Ok(read));
        let _ = panel.mark(&category_id, &item_id, true);
        let started = std::time::Instant::now();
        while panel.checklist.is_none()
        {
            assert!(started.elapsed() < std::time::Duration::from_secs(20), "the read never ended");
            if let Some(result) = panel.load.take_finished()
            {
                panel.show(result);
            }
        }
        let shown = panel.checklist.as_ref().expect("the checklist");
        assert_eq!(state_of(shown, category, item), Some(true), "{category_id}/{item_id}");
    }

    #[test]
    fn opening_another_game_drops_the_read_that_still_runs()
    {
        let context = egui::Context::default();
        let mut panel = CompletionPanelState::default();
        let (release, wait) = std::sync::mpsc::channel::<()>();
        panel.load.start_if_behind(&context, 1, move || {
            let _ = wait.recv_timeout(std::time::Duration::from_secs(20));
            return Err("the first game's answer".to_string());
        });
        panel.open_game(Path::new("X:/second-game"));
        let _ = release.send(());
        assert!(!panel.is_loading());
        assert!(panel.load.take_finished().is_none());
    }

    #[test]
    fn a_category_of_the_users_own_map_file_leads_to_the_map()
    {
        let game = crate::test_support::test_fixture_root("panel-own-map-layer");
        let path = crate::capabilities::world_map::own_files::own_map_path(&game);
        fs::create_dir_all(path.parent().expect("a folder")).expect("create the map folder");
        fs::write(&path, "[[layer]]\ncategory = \"schools\"\npositions = [[1.0, 2.0]]\n").expect("write the map file");
        let on_map = OnMap::of("gta-sa", &game, &game);
        assert!(!on_map.symbols.is_empty(), "the map gives its categories signs");
        assert!(on_map.categories.contains("schools") && on_map.categories.contains("tags"), "{on_map:?}");
        assert!(on_map.is_in_metres, "the package says how fast its world is crossed");
        assert!(on_map.has_world, "and where its shapes are");
        fs::remove_dir_all(&game).expect("clean up");
    }

    #[test]
    fn a_file_no_package_reads_is_refused_with_its_name()
    {
        let mut source = SaveSource::default();
        source.pick(crate::test_support::repository_root().join("Cargo.toml"));
        let refused = Checklist::read(
            &source.request(Path::new("X:/no-such-game")),
            &ManualMarks::default(),
        );
        let message = refused.err().expect("a file that is no save is refused");
        assert!(message.contains("Cargo.toml"), "{message}");
    }

    #[test]
    fn a_part_of_a_save_is_told_as_cut_off()
    {
        let root = crate::test_support::test_fixture_root("panel-half-save");
        let save = root.join("half.bbsave");
        fs::write(&save, [0; 9]).expect("write a part of a save");
        let mut source = SaveSource::default();
        source.pick(save);
        let refused = Checklist::read(&source.request(&root), &ManualMarks::default());
        let message = refused.err().expect("a part of a save is refused");
        assert!(message.contains("has 9 bytes") && message.contains("cut off"), "{message}");
        fs::remove_dir_all(&root).expect("clean up");
    }
}
