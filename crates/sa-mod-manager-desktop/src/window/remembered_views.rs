//! How the user left the map and the checklist of each game: what is hidden, how
//! the list is put together and where the map was looked at. A game opens the
//! way it was left.

use super::{CardOrder, ChecklistFilter, ChecklistGrouping, ManagerWindow};
use crate::capabilities::world_map::route::{StopOrder, Travel};
use crate::preferences::UiPreferences;
use eframe::egui::pos2;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// No map is closer than this, whatever the file says.
const CLOSEST_KEPT: f32 = 64.0;

/// One game's view, as the preferences file keeps it. A value this program does
/// not know counts as the default one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct GameView
{
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    hidden: BTreeSet<String>,
    /// The places that the map leaves out at first and that the user asked for.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    opened_places: BTreeSet<String>,
    only_missing: bool,
    /// Only what can be done at this point of the story is on the map.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    only_now: bool,
    nearest_first: bool,
    /// The list beside the map is folded away.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    list_folded: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    ungrouped: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    names_hidden: bool,
    /// There is no small map when one is close up.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    small_map_hidden: bool,
    /// The picture is dimmed, not in the game's own colours.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    dimmed: bool,
    /// The world itself is shown in the place of the picture.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    satellite: bool,
    /// The symbols of the manager stand on the markers, not the icons of the game.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    icons_hidden: bool,
    /// The closed areas are not drawn.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    closed_hidden: bool,
    /// Nor is who holds which part of the city.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    turf_hidden: bool,
    /// The map does not show where the player of the running game is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    live_hidden: bool,
    /// What the player has not been to is covered.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    unseen_covered: bool,
    /// The boundaries of all districts are drawn.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    boundaries_shown: bool,
    /// Routes lead into closed areas as well.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    through_closed: bool,
    /// How routes are travelled, unless it is the usual way.
    #[serde(skip_serializing_if = "String::is_empty")]
    travel: String,
    /// Which stop of a route comes after which, unless it is the usual order.
    #[serde(skip_serializing_if = "String::is_empty")]
    order: String,
    /// The city or county that the map shows, and the one the checklist lists.
    #[serde(skip_serializing_if = "Option::is_none")]
    map_region: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    listed_region: Option<String>,
    /// The one of the characters whose things the map shows, and the checklist.
    #[serde(skip_serializing_if = "Option::is_none")]
    map_character: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    listed_character: Option<String>,
    /// The zoom and the middle of the map, unless all of it was shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    looked_at: Option<(f32, [f32; 2])>,
    #[serde(skip_serializing_if = "String::is_empty")]
    listed: String,
    /// Only what the game's own 100% needs is listed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    counted_only: bool,
    /// Which cards of the checklist stand first, unless they are as the package has them.
    #[serde(skip_serializing_if = "String::is_empty")]
    card_order: String,
    /// The lists of the checklist begin with what lies nearest.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    listed_nearest_first: bool,
    /// Numbered things stand in a list, and not on a board.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    numbers_listed: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    grouped: String,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    opened: BTreeSet<String>,
    /// The regions whose districts are folded away.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    folded: BTreeSet<String>,
    /// The categories the player goes for.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    goals: BTreeSet<String>,
}

/// The views of all games, by their folder.
#[derive(Clone, Debug, Default)]
pub(crate) struct RememberedViews
{
    by_game: BTreeMap<String, GameView>,
    /// The game whose view the panels show now.
    open: Option<String>,
    /// The games this window had open. What it knows of the others is as old as
    /// the window.
    opened: BTreeSet<String>,
}

impl RememberedViews
{
    pub(super) fn new(by_game: BTreeMap<String, GameView>) -> Self
    {
        return Self { by_game, ..Self::default() };
    }

    /// Every view with that of the open game as it is now. A game that is shown
    /// as at first needs no entry.
    fn with(&self, now: GameView) -> BTreeMap<String, GameView>
    {
        let mut views = self.by_game.clone();
        if let Some(open) = &self.open
        {
            views.insert(open.clone(), now);
        }
        views.retain(|_, view| return *view != GameView::default());
        return views;
    }

    /// `kept` with the views in the file of the games that only another window
    /// had open.
    fn beside_others(&self, mut kept: BTreeMap<String, GameView>, on_disk: BTreeMap<String, GameView>) -> BTreeMap<String, GameView>
    {
        kept.retain(|game, _| return self.opened.contains(game));
        kept.extend(on_disk.into_iter().filter(|(game, _)| return !self.opened.contains(game)));
        return kept;
    }

    /// Keep the view of the game that was open and return that of `game`.
    /// `None` leaves the panels as they are: this is the first game opened, and
    /// nothing is known about it.
    fn change_to(&mut self, game: String, now: GameView) -> Option<GameView>
    {
        self.by_game = self.with(now);
        self.opened.insert(game.clone());
        let is_first = self.open.is_none();
        let view = self.by_game.get(&game).cloned();
        self.open = Some(game);
        return if is_first { view } else { Some(view.unwrap_or_default()) };
    }
}

fn game_key(game_root: &Path) -> String
{
    return game_root.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
}

fn filter_name(filter: ChecklistFilter) -> &'static str
{
    return match filter
    {
        ChecklistFilter::ToDo => "",
        ChecklistFilter::Now => "now",
        ChecklistFilter::Ending => "ending",
        ChecklistFilter::Missed => "missed",
        ChecklistFilter::All => "all",
        ChecklistFilter::Done => "done",
    };
}

fn filter_named(name: &str) -> ChecklistFilter
{
    return match name
    {
        "now" => ChecklistFilter::Now,
        "ending" => ChecklistFilter::Ending,
        "missed" => ChecklistFilter::Missed,
        "all" => ChecklistFilter::All,
        "done" => ChecklistFilter::Done,
        _ => ChecklistFilter::ToDo,
    };
}

fn grouping_name(grouping: ChecklistGrouping) -> &'static str
{
    return match grouping
    {
        ChecklistGrouping::Category => "",
        ChecklistGrouping::Area => "district",
        ChecklistGrouping::Region => "region",
        ChecklistGrouping::Nearest => "nearest",
        ChecklistGrouping::Story => "story",
        ChecklistGrouping::Person => "person",
    };
}

fn grouping_named(name: &str) -> ChecklistGrouping
{
    return match name
    {
        "district" => ChecklistGrouping::Area,
        "region" => ChecklistGrouping::Region,
        "nearest" => ChecklistGrouping::Nearest,
        "story" => ChecklistGrouping::Story,
        "person" => ChecklistGrouping::Person,
        _ => ChecklistGrouping::Category,
    };
}

impl ManagerWindow
{
    /// The view of every game, for the preferences file.
    pub(super) fn views_to_keep(&self) -> BTreeMap<String, GameView>
    {
        return self.views.with(self.view_now());
    }

    /// Write the preferences, without taking back what another window kept of
    /// the games it shows.
    pub(super) fn save_preferences(&self, mut preferences: UiPreferences)
    {
        if let Some(on_disk) = UiPreferences::load_written()
        {
            preferences.views = self.views.beside_others(preferences.views, on_disk.views);
        }
        preferences.save();
    }

    /// Open the panels the way the game in `game_root` was left. The caller
    /// passes the view from before the panels were emptied.
    pub(super) fn show_view_of(&mut self, game_root: &Path, before: GameView)
    {
        if let Some(view) = self.views.change_to(game_key(game_root), before)
        {
            self.show_view(view);
        }
    }

    pub(super) fn view_now(&self) -> GameView
    {
        let map = &self.map_panel;
        let camera = map.live.view_to_keep(map.camera);
        return GameView {
            hidden: map.hidden_categories.clone(),
            opened_places: map.opened_places.clone(),
            only_missing: map.only_missing,
            only_now: map.only_now,
            nearest_first: map.nearest_first,
            list_folded: map.list_folded,
            ungrouped: map.ungrouped,
            names_hidden: map.names_hidden,
            small_map_hidden: map.small_map_hidden,
            dimmed: map.dimmed,
            satellite: map.satellite.is_wanted,
            icons_hidden: map.icons_hidden,
            closed_hidden: map.closed_hidden,
            turf_hidden: map.turf_hidden,
            live_hidden: map.live_hidden,
            unseen_covered: map.unseen_covered,
            boundaries_shown: map.boundaries_shown,
            through_closed: map.through_closed,
            travel: if map.travel == Travel::default() { String::new() } else { map.travel.id().to_string() },
            order: if map.order == StopOrder::default() { String::new() } else { map.order.id().to_string() },
            map_region: map.region.clone(),
            listed_region: self.completion.region.clone(),
            map_character: map.character.clone(),
            listed_character: self.completion.character.clone(),
            looked_at: (!map.is_home()).then_some((camera.zoom, [camera.center.x, camera.center.y])),
            listed: filter_name(self.completion.filter).to_string(),
            counted_only: self.completion.counted_only,
            card_order: self.completion.order.id().to_string(),
            listed_nearest_first: self.completion.nearest_first,
            numbers_listed: self.completion.numbers_listed,
            grouped: grouping_name(self.completion.grouping).to_string(),
            opened: self.completion.expanded.clone(),
            folded: self.completion.folded.clone(),
            goals: self.completion.goals.clone(),
        };
    }

    fn show_view(&mut self, view: GameView)
    {
        self.map_panel.hidden_categories = view.hidden;
        self.map_panel.opened_places = view.opened_places;
        self.map_panel.only_missing = view.only_missing;
        self.map_panel.only_now = view.only_now;
        self.map_panel.nearest_first = view.nearest_first;
        self.map_panel.list_folded = view.list_folded;
        self.map_panel.ungrouped = view.ungrouped;
        self.map_panel.names_hidden = view.names_hidden;
        self.map_panel.small_map_hidden = view.small_map_hidden;
        self.map_panel.dimmed = view.dimmed;
        self.map_panel.satellite.is_wanted = view.satellite;
        self.map_panel.icons_hidden = view.icons_hidden;
        self.map_panel.closed_hidden = view.closed_hidden;
        self.map_panel.turf_hidden = view.turf_hidden;
        self.map_panel.live_hidden = view.live_hidden;
        self.map_panel.unseen_covered = view.unseen_covered;
        self.map_panel.boundaries_shown = view.boundaries_shown;
        self.map_panel.through_closed = view.through_closed;
        self.map_panel.travel = Travel::from_id(&view.travel).unwrap_or_default();
        self.map_panel.order = StopOrder::from_id(&view.order).unwrap_or_default();
        self.map_panel.region = view.map_region;
        self.completion.region = view.listed_region;
        self.map_panel.character = view.map_character;
        self.completion.character = view.listed_character;
        self.map_panel.forget_view();
        if let Some((zoom, [x, y])) = view.looked_at
        {
            self.map_panel.camera.look_at(pos2(x, y), zoom.min(CLOSEST_KEPT));
        }
        self.completion.filter = filter_named(&view.listed);
        self.completion.counted_only = view.counted_only;
        self.completion.order = CardOrder::from_id(&view.card_order);
        self.completion.nearest_first = view.listed_nearest_first;
        self.completion.numbers_listed = view.numbers_listed;
        self.completion.grouping = grouping_named(&view.grouped);
        self.completion.expanded = view.opened;
        self.completion.folded = view.folded;
        self.completion.goals = view.goals;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn hiding(category: &str) -> GameView
    {
        return GameView { hidden: BTreeSet::from([category.to_string()]), ..GameView::default() };
    }

    #[test]
    fn each_game_opens_the_way_it_was_left()
    {
        let mut views = RememberedViews::new(BTreeMap::from([("second".to_string(), hiding("tags"))]));
        // Nothing is known of the first game, so its panels stay as they are.
        assert_eq!(views.change_to("first".to_string(), GameView::default()), None);
        assert_eq!(views.change_to("second".to_string(), hiding("races")), Some(hiding("tags")));
        assert_eq!(views.change_to("first".to_string(), hiding("tags")), Some(hiding("races")));
        // A game never seen before does not take over what another one hides.
        assert_eq!(views.change_to("third".to_string(), hiding("races")), Some(GameView::default()));
        let kept: Vec<String> = views.with(GameView::default()).into_keys().collect();
        assert_eq!(kept, ["first", "second"]);
    }

    #[test]
    fn the_view_another_window_kept_of_its_game_stays()
    {
        let known = BTreeMap::from([("mine".to_string(), hiding("tags")), ("theirs".to_string(), hiding("tags")), ("gone".to_string(), hiding("tags"))]);
        let mut views = RememberedViews::new(known);
        assert_eq!(views.change_to("mine".to_string(), GameView::default()), Some(hiding("tags")));
        let on_disk = BTreeMap::from([("mine".to_string(), hiding("cds")), ("theirs".to_string(), hiding("races"))]);
        let written = views.beside_others(views.with(hiding("jumps")), on_disk.clone());
        assert_eq!(written, BTreeMap::from([("mine".to_string(), hiding("jumps")), ("theirs".to_string(), hiding("races"))]));
        // A game shown as at first again needs no entry.
        let written = views.beside_others(views.with(GameView::default()), on_disk);
        assert_eq!(written, BTreeMap::from([("theirs".to_string(), hiding("races"))]));
    }

    #[test]
    fn a_view_reads_back_and_forgives_what_it_does_not_know()
    {
        let view = GameView { looked_at: Some((3.0, [0.25, 0.75])), list_folded: true, listed: "all".to_string(), goals: BTreeSet::from(["races".to_string()]), ..hiding("tags") };
        let text = serde_json::to_string(&view).expect("a view is plain data");
        assert_eq!(serde_json::from_str::<GameView>(&text).expect("it reads back"), view);
        let later: GameView = serde_json::from_str(r#"{"grouped":"weather","colors":3}"#).expect("a later one reads");
        assert_eq!(grouping_named(&later.grouped), ChecklistGrouping::Category);
    }

    #[test]
    fn one_folder_has_one_view_however_it_is_written()
    {
        assert_eq!(game_key(Path::new("C:\\Games\\Demo\\")), game_key(Path::new("c:/games/demo")));
    }
}
