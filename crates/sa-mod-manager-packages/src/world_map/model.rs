//! Markers for the world map: progress item state joined with codec positions.

use crate::adapter_codecs::{CodecSet, own_words};
use crate::package_store::platform_packages;
use crate::progress::{
    Gains, ItemFields, ItemStanding, ManualMarks, ProgressItem, ProgressLayout, ProgressReport, SaveToCheck, item_key, load_checklist, parse_progress_with_codecs,
    unmarkable_items,
};
use crate::save_layout::{AnnotatedLayout, UsedPackage};
use crate::progress::{BesideSave, Facts};
use crate::search_words::SearchWords;
use crate::prelude::*;
use super::areas::{DistrictPlace, Districts};
use sa_mod_manager_foundation::at_once::{answer_of, each_of};
use super::boundary::AreaGround;
use super::closed::{ClosedArea, Opening, closed_in};
use super::explored::{Explored, ExploredSpec, explored_in};
use super::heights::PlaceHeights;
use super::icons::{Icons, missing_icons, read_icons};
use super::live::LiveCounts;
use super::tally::{Tally, leaves_some_open, tallies};
use super::territories::{Territories, territories_in};
use super::own_files::OtherInstalls;
use super::places::{ItemPlaces, first_names, place_items};
use super::regions::{RegionTallies, region_name};
use super::roads::RoadNetwork;
use super::route::{Travel, Ways};
use super::schema::{
    AreaSource, ClosedSpec, ImageSource, LayerSpec, PlayerAt, PlayerSpec, PositionSource, TransformSpec, WorldMapLayout, parse_world_map,
};
use super::route::distance;
use super::transform::MapTransform;
use super::useful_places::{Venue, UsefulPlaces, UsefulPlacesSpec};
use super::{MapImage, MarkerPosition, NamedArea, NumberedPlaces, PlaceNumbers};
use std::borrow::Cow;
use std::sync::Arc;

/// The marker's state from the progress engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkerState
{
    Done,
    Missing,
    Unknown,
}

/// A place where an item can be begun, and what lies around it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StartPlace
{
    pub world: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// Where the item ends when it is begun here, if not where it begins.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<[f64; 2]>,
}

/// One map marker: a progress item plus its world position when known.
#[derive(Clone, Debug, Serialize)]
pub struct MapMarker
{
    pub package: String,
    pub category: String,
    pub item_id: String,
    pub item_name: String,
    pub state: MarkerState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub world: Option<[f64; 2]>,
    /// The district it is in, by the name the game shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// The city or county that the district is a part of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// The district beside it, where it lies outside every one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
    /// When it can be done, unless it is done or the package does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub standing: Option<ItemStanding>,
    /// Who gives it to the player.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// The game's own mark for it, by its name in the model's icons.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Who of the characters can do it, when not all of them can.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub characters: Vec<String>,
    /// Further places where it can be begun just as well as at `world`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<StartPlace>,
    /// Where it ends, such as the landing of a jump.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<[f64; 2]>,
    /// All places it can have, when the save says at which one it is.
    #[serde(skip)]
    pub numbered: Option<Arc<NumberedPlaces>>,
    /// The checklist of this save leaves the item out: only some installs have
    /// it, and the save has no record of it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_left_out: bool,
    /// The save only counts the items of the category, and some are missing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_perhaps_missing: bool,
    /// Whether the game's own 100% needs it in this save; `None` when the package does
    /// not say what that needs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_needed: Option<bool>,
}

/// Whether a name has its place in brackets, as `Jump (water off the pier) 2` does. A number
/// in them, as in `The Pier (oyster 4)`, says which one it is and not where.
pub(super) fn says_where_it_is(name: &str) -> bool
{
    let inside = name.split_once('(').and_then(|(_, behind)| return Some(behind.split_once(')')?.0));
    return inside.is_some_and(|inside| return !inside.chars().any(|letter| return letter.is_ascii_digit()));
}

/// `Union Square`, or `near Union Square` for what lies beside it.
pub(crate) fn district_in_words<'d>(area: Option<&'d str>, beside: Option<&str>) -> Option<Cow<'d, str>>
{
    return area.map(Cow::Borrowed).or_else(|| return beside.map(|name| return Cow::Owned(format!("near {name}"))));
}

impl MapMarker
{
    /// The district it is in, or the one beside it.
    pub fn district(&self) -> Option<&str>
    {
        return self.area.as_deref().or(self.beside.as_deref());
    }

    /// The same as it reads behind a name.
    pub fn district_in_words(&self) -> Option<Cow<'_, str>>
    {
        return district_in_words(self.area.as_deref(), self.beside.as_deref());
    }

    /// An item without a place, of which no report has said anything yet.
    pub(super) fn of_item(package: &str, category: &str, item: &ProgressItem) -> Self
    {
        return Self {
            package: package.to_string(),
            category: category.to_string(),
            item_id: item.id.clone(),
            item_name: item.name.clone(),
            state: MarkerState::Unknown,
            world: None,
            area: None,
            region: None,
            beside: None,
            standing: None,
            person: None,
            icon: None,
            characters: Vec::new(),
            others: Vec::new(),
            end: None,
            numbered: None,
            is_left_out: false,
            is_perhaps_missing: false,
            is_needed: None,
        };
    }

    /// Take over what a report says of the item. One that the checklist does not
    /// have any more is unknown.
    pub fn restate(&mut self, progress: &ProgressLayout, report: &ProgressReport)
    {
        let definition = progress.categories.iter().find(|category| return category.id == self.category);
        let category = report.categories.iter().find(|category| return category.id == self.category);
        let index = definition.and_then(|definition| return definition.items.iter().position(|item| return item.id == self.item_id));
        let state = index.and_then(|index| return category?.item_states.get(index).copied().flatten());
        self.state = match state
        {
            Some(true) => MarkerState::Done,
            Some(false) => MarkerState::Missing,
            None => MarkerState::Unknown,
        };
        self.is_left_out =
            definition.zip(category).is_some_and(|(definition, category)| return !definition.is_listed(category, &self.item_id));
        self.is_perhaps_missing = self.state == MarkerState::Unknown && !self.is_left_out && category.is_some_and(leaves_some_open);
        let needed = definition.zip(category).map(|(definition, category)| return definition.needed_items(category));
        self.is_needed = progress.tells_needed().then(|| return needed?.get(index?).copied()).flatten();
        let story = report.story.as_ref();
        self.standing = story.and_then(|story| return story.of(&self.category, &self.item_id)).cloned();
        self.person = story.and_then(|story| return story.giver_of(&self.category, &self.item_id)).map(str::to_string);
        let who_can = story.map(|story| return story.who_can(&self.category, &self.item_id)).unwrap_or_default();
        self.characters = who_can.into_iter().map(str::to_string).collect();
    }

    /// Go to the place that a save has for it, when it is not always at the same one.
    pub fn go_to_its_place(&mut self, numbers: PlaceNumbers<'_>)
    {
        let Some(numbered) = &self.numbered else
        {
            return;
        };
        let (place, end) = numbered.chosen(&item_key(&self.category, &self.item_id), numbers).unzip();
        self.world = place.as_ref().map(|place| return place.world);
        (self.area, self.region) = place.map(|place| return (place.area, place.region)).unwrap_or_default();
        self.end = end.flatten();
    }

    /// Whether it is left to do, as far as the save tells.
    pub fn is_open(&self) -> bool
    {
        return !self.is_left_out && (self.state == MarkerState::Missing || self.is_perhaps_missing);
    }

    /// Every place where it can be begun, the one that stands for it first.
    pub fn starts(&self) -> impl Iterator<Item = [f64; 2]> + '_
    {
        return self.world.into_iter().chain(self.others.iter().map(|other| return other.world));
    }

    /// Let one of its other places stand for it. Says whether it has that place.
    pub fn begin_at(&mut self, place: [f64; 2]) -> bool
    {
        let is_there = |world: [f64; 2]| return world.map(f64::to_bits) == place.map(f64::to_bits);
        let (Some(world), Some(other)) = (self.world.as_mut(), self.others.iter_mut().find(|other| return is_there(other.world))) else
        {
            return self.world.is_some_and(is_there);
        };
        std::mem::swap(world, &mut other.world);
        std::mem::swap(&mut self.area, &mut other.area);
        std::mem::swap(&mut self.region, &mut other.region);
        std::mem::swap(&mut self.end, &mut other.end);
        return true;
    }

    /// Let the place that is nearest to any of the `players` who can do it stand for it.
    pub fn begin_near(&mut self, players: &[PlayerPlace])
    {
        if self.others.is_empty()
        {
            return;
        }
        let way_to = |place: [f64; 2]| return nearest_player(players, &self.characters, place).map(|(_, way)| return way);
        let ways = self.starts().filter_map(|place| return Some((place, way_to(place)?)));
        if let Some((nearest, _)) = ways.min_by(|left, right| return left.1.total_cmp(&right.1))
        {
            self.begin_at(nearest);
        }
    }

    /// Whether this one of the characters can do it.
    #[must_use]
    pub fn can_be_done_by(&self, character: &str) -> bool
    {
        return self.characters.is_empty() || self.characters.iter().any(|name| return name == character);
    }

    /// Whether it lies in the region of this name. What has no place lies in none,
    /// and not elsewhere either.
    pub fn is_in_region(&self, name: &str) -> bool
    {
        return self.world.is_some() && region_name(self.region.as_deref()) == name;
    }

    /// Who gives it to the player, unless its own name says so already.
    pub fn giver(&self) -> Option<&str>
    {
        return self.person.as_deref().filter(|person| return *person != self.item_name);
    }

    /// Whether its time in the story has not come or is over.
    pub fn is_shut(&self) -> bool
    {
        return self.standing.as_ref().is_some_and(|standing| return standing.availability.is_shut());
    }

    /// Whether it is left to do and can be done at this point of the story.
    pub fn can_be_done_now(&self) -> bool
    {
        return self.state != MarkerState::Done && !self.is_left_out && !self.is_shut();
    }
}

/// Where a character of the player was when the game was saved.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlayerPlace
{
    /// The character, in a game with more than one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub world: [f64; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// The save names a place the game goes on from, not where the player was.
    pub is_start: bool,
    /// The save does not say where this character is, and this is their house.
    pub is_home: bool,
    /// The one the game was saved with. The others are where they were last.
    pub is_played: bool,
    /// The game runs, and this is where the player is in it. The save says something else.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_live: bool,
}

/// Who of the players is the nearest to a place, and how far away. Somebody who cannot do
/// what is there does not count, unless nobody who can has a known place.
pub fn nearest_player<'p>(players: &'p [PlayerPlace], who_can: &[String], place: [f64; 2]) -> Option<(&'p PlayerPlace, f64)>
{
    let can = |player: &&PlayerPlace| return who_can.is_empty() || player.name.as_ref().is_none_or(|name| return who_can.contains(name));
    let nearest = |players: &mut dyn Iterator<Item = &'p PlayerPlace>| {
        return players.map(|player| return (player, distance(player.world, place))).min_by(|one, other| return one.1.total_cmp(&other.1));
    };
    return nearest(&mut players.iter().filter(can)).or_else(|| return nearest(&mut players.iter()));
}

impl PlayerPlace
{
    /// The name, of one whom the game was not saved with.
    pub fn name_of_other(&self) -> Option<&str>
    {
        return self.name.as_deref().filter(|_| return !self.is_played);
    }
}

/// The whole map model for one save and package.
#[derive(Clone, Debug)]
pub struct WorldMapModel
{
    pub package: UsedPackage,
    pub layout: WorldMapLayout,
    pub progress: ProgressReport,
    /// What the categories and what is left of them are worth in the game's own percentage.
    pub gains: Gains,
    pub markers: Vec<MapMarker>,
    pub players: Vec<PlayerPlace>,
    /// Why an item cannot be marked in this save, by category and item; an item
    /// that is not here can be.
    pub unmarkable: BTreeMap<(String, String), String>,
    pub landmarks: Arc<Landmarks>,
    /// The places that the map lists for themselves, with what they serve.
    pub venues: Vec<Venue>,
    /// Where the player had better not go in this save. What stays closed for
    /// good comes last, then the worst.
    pub closed: Vec<Arc<ClosedArea>>,
    /// Who holds which part of the city, in a game with gangs that do.
    pub territories: Option<Territories>,
    /// Where the player has been, in a game that hides the rest of its map.
    pub explored: Option<Explored>,
    pub image: Option<MapImage>,
    pub image_source_identity: Option<String>,
    /// The game's own marks, by the names of their textures. A marker that has
    /// none is drawn with the symbol of its category.
    pub icons: Arc<Icons>,
    /// How the running game stands beside its save, when the map counts along with it.
    pub beside_save: Option<BesideSave>,
}

impl WorldMapModel
{
    /// The picture of the game's own mark for an item.
    pub fn icon_of(&self, marker: &MapMarker) -> Option<&MapImage>
    {
        return self.icons.get(marker.icon.as_ref()?);
    }

    /// The game's own mark for a checklist category.
    pub fn icon_of_category(&self, category: &str) -> Option<&MapImage>
    {
        return self.icons.get(self.layout.icons.as_ref()?.categories.get(category)?);
    }

    /// The game's own mark for someone who gives the player something.
    pub fn icon_of_person(&self, name: &str) -> Option<&MapImage>
    {
        return self.icons.get(self.layout.icons.as_ref()?.people.get(name)?);
    }

    /// The game's own mark for the player.
    pub fn icon_of_player(&self) -> Option<&MapImage>
    {
        return self.icons.get(self.layout.icons.as_ref()?.player.as_ref()?);
    }

    /// Read from a save what lies over the map: what is closed, who holds which
    /// part of the city, where the player has been, and what is left in the shops. The
    /// markers stay.
    pub fn read_overlays(&mut self, progress: &ProgressLayout, report: &ProgressReport, annotated: &AnnotatedLayout)
    {
        self.gains = progress.gains(report);
        self.venues = Venue::all(&self.landmarks.useful_places, &self.package.id, progress, report);
        self.closed = closed_in(&self.landmarks.closed, progress, report);
        let territories = self.layout.territories.as_ref();
        self.territories =
            territories.and_then(|spec| return territories_in(spec, &self.landmarks.turf, progress, report, annotated));
        let (quarters, bounds) = (&self.landmarks.quarters, self.layout.transform.bounds);
        let explored = self.layout.explored.as_ref();
        self.explored = explored.and_then(|spec| return explored_in(spec, quarters, progress, report, annotated, bounds));
    }

    /// Find one marker by package, category and item id.
    pub fn find_marker(&self, package: &str, category: &str, item: &str) -> Option<&MapMarker>
    {
        return self.markers.iter().find(|marker| {
            marker.package == package && marker.category == category && marker.item_id == item
        });
    }

    /// The least and the greatest place of the part of the world that the picture and
    /// everything on the map lie in. None without a picture.
    pub fn reach(&self) -> Option<[[f64; 2]; 2]>
    {
        let image = self.image.as_ref()?;
        let [width, height] = [f64::from(image.width), f64::from(image.height)];
        let transform = MapTransform::fit(&self.layout.transform, width, height).ok()?;
        let corners = [[0.0, 0.0], [width, 0.0], [0.0, height], [width, height]];
        let corners = corners.into_iter().filter_map(|corner| return transform.pixel_to_world(corner).ok());
        let players = self.players.iter().map(|player| return player.world);
        let places = corners.chain(self.markers.iter().filter_map(|marker| return marker.world)).chain(players);
        return places.fold(None, |reach, [x, y]| {
            let [least, greatest] = reach.unwrap_or([[x, y]; 2]);
            return Some([[least[0].min(x), least[1].min(y)], [greatest[0].max(x), greatest[1].max(y)]]);
        });
    }

    /// The district that a place of the world is in.
    pub fn district_at(&self, world: [f64; 2]) -> Option<&str>
    {
        return self.landmarks.districts.name_at(world);
    }

    /// The city, county or borough that a place of the world is in.
    pub fn region_at(&self, world: [f64; 2]) -> Option<&str>
    {
        return self.landmarks.districts.region_at(world);
    }

    /// The names of the districts and where they are, the largest first.
    pub fn districts(&self) -> Vec<DistrictPlace>
    {
        return self.landmarks.districts.places();
    }

    /// The ground of a district or a region, by its name.
    pub fn ground_of(&self, name: &str) -> Option<AreaGround>
    {
        return self.landmarks.districts.ground_of(name);
    }

    /// The worst of the closed areas that a place lies in.
    pub fn closed_at(&self, world: [f64; 2]) -> Option<&Arc<ClosedArea>>
    {
        return self.closed.iter().rev().find(|area| return area.contains(world));
    }

    /// Whether ways over the roads can be found, and not only through the air.
    pub fn has_roads(&self) -> bool
    {
        return self.landmarks.roads.is_some();
    }

    /// What finds the ways for one kind of travel. Without roads it is always the air.
    pub fn ways(&self, travel: Travel) -> Ways<'_>
    {
        return match (travel, &self.landmarks.roads)
        {
            (Travel::Road(aim), Some(roads)) =>
            {
                let outlines = self.closed.iter().flat_map(|area| return &area.outlines);
                Ways::Road(roads.ways(aim, &outlines.map(Vec::as_slice).collect::<Vec<_>>()))
            }
            _ => Ways::Air { speed: self.layout.routes.air_speed },
        };
    }

    /// Everyone who gives something that is on the map, as the package orders them.
    pub fn people(&self) -> Vec<&str>
    {
        let people = self.progress.story.iter().flat_map(|story| return story.people());
        let has_marker = |name: &&str| return self.markers.iter().any(|marker| return marker.person.as_deref() == Some(*name));
        return people.map(String::as_str).filter(has_marker).collect();
    }

    /// Let `place` stand for everything that can be begun there.
    pub fn begin_at(&mut self, place: [f64; 2])
    {
        for marker in &mut self.markers
        {
            marker.begin_at(place);
        }
    }

    /// Let the place nearest to where the player saved stand for what can be begun
    /// at several.
    pub fn begin_near_the_players(&mut self)
    {
        for marker in &mut self.markers
        {
            marker.begin_near(&self.players);
        }
    }

    /// Where the player goes on in another save of this game, the character that is played
    /// first.
    #[must_use]
    pub fn players_in(&self, progress: &ProgressLayout, annotated: &AnnotatedLayout) -> Vec<PlayerPlace>
    {
        let ground = Grounded { markers: &self.markers, landmarks: &self.landmarks };
        return player_places(&self.layout.players, annotated, progress, &ground);
    }

    /// The player at a place of the running game.
    #[must_use]
    pub fn live_player(&self, world: [f64; 2]) -> PlayerPlace
    {
        let area = self.landmarks.districts.name_at(world).map(str::to_string);
        return PlayerPlace { name: None, world, area, is_start: false, is_home: false, is_played: true, is_live: true };
    }

    /// Everyone the player can be, where the package says what only some of them can do.
    pub fn characters(&self) -> &[String]
    {
        return self.progress.story.as_ref().map(|story| return story.characters()).unwrap_or_default();
    }

    /// What is done in each region, of all that has a place and is listed.
    pub fn regions(&self) -> RegionTallies<'_>
    {
        let placed = self.markers.iter().filter(|marker| return marker.world.is_some() && !marker.is_left_out);
        let items = placed.map(|marker| return (marker.region.as_deref(), marker.category.as_str(), marker.state));
        return RegionTallies::told_by(&self.progress, items);
    }

    /// How much is done of some of the markers, category by category. What the
    /// checklist leaves out is not counted.
    pub fn tallies<'m>(&self, markers: impl IntoIterator<Item = &'m MapMarker>) -> BTreeMap<&'m str, Tally>
    {
        let listed = markers.into_iter().filter(|marker| return !marker.is_left_out);
        return tallies(&self.progress, listed.map(|marker| return (marker.category.as_str(), marker.state)));
    }

    /// The same of all their categories together.
    pub fn tally<'m>(&self, markers: impl IntoIterator<Item = &'m MapMarker>) -> Tally
    {
        return self.tallies(markers).into_values().fold(Tally::default(), Tally::and);
    }

    /// What the map lacks and why, in sentences for the user.
    pub fn notes(&self) -> &[String]
    {
        return &self.layout.notes;
    }

    /// The characters that the save has no place for.
    pub fn unplaced_players(&self) -> Vec<&str>
    {
        return self
            .layout
            .players
            .iter()
            .filter_map(|player| return player.name.as_deref())
            .filter(|name| return self.players.iter().all(|placed| return placed.name.as_deref() != Some(*name)))
            .collect();
    }

    /// The name of a checklist category as people read it.
    pub fn category_name<'a>(&'a self, id: &'a str) -> &'a str
    {
        return self.progress.categories.iter().find(|category| return category.id == id).map_or(id, |category| return category.name.as_str());
    }

    /// What the package says of the marker's item that has these words in it.
    pub fn fact_with(&self, marker: &MapMarker, words: &SearchWords) -> Option<&str>
    {
        return self.facts_of(marker)?.with_words(words);
    }

    fn facts_of(&self, marker: &MapMarker) -> Option<&Facts>
    {
        return Some(&self.progress.story.as_ref()?.of(&marker.category, &marker.item_id)?.facts);
    }

    /// Whether each of the words is in the marker's own name, or that of its category, its
    /// district or who gives it, or in what the package says of it while it is open.
    /// Without words every marker fits.
    pub fn fits_search(&self, marker: &MapMarker, words: &SearchWords) -> bool
    {
        let names = [&marker.item_name, &marker.item_id, &marker.category].map(String::as_str);
        let others = [Some(self.category_name(&marker.category)), marker.district(), marker.person.as_deref()];
        let told: Vec<&str> = names.into_iter().chain(others.into_iter().flatten()).collect();
        return words.left_by(&told).iter().all(|word| return self.facts_of(marker).is_some_and(|facts| return facts.have_word(word)));
    }

    /// Marker counts (total, done and missing) of every category on the map.
    /// A checklist category without a layer has no markers and is left out.
    pub fn category_counts(&self) -> Vec<(&str, usize, usize, usize)>
    {
        let tallies = self.tallies(&self.markers);
        let categories = self.progress.categories.iter().map(|category| return category.id.as_str());
        let counted = categories.filter_map(|id| return Some((id, tallies.get(id)?)));
        return counted.map(|(id, tally)| return (id, tally.total, tally.done, tally.missing)).collect();
    }
}

/// One world-map load request.
pub struct WorldMapLoadRequest<'a>
{
    /// The save, and the files beside it that hold a part of its checklist.
    pub save: SaveToCheck<'a>,
    pub game_root: &'a Path,
    /// For a map without places: see [`load_map_layout`].
    pub other_installs: OtherInstalls<'a>,
    pub install_root: &'a Path,
    pub marks: &'a ManualMarks,
    /// The size of the picture the caller already holds from an earlier load of
    /// this game's map. It is then not read again, and the model has none.
    pub held_picture: Option<[u32; 2]>,
    /// What the running game has counted since, for the map to say how that stands.
    pub counts: Option<&'a LiveCounts>,
}

pub(super) fn codecs_of_package(id: &str) -> Result<CodecSet, AppError>
{
    let packages = platform_packages()
        .ok_or_else(|| return AppError::Usage("the package folders cannot be read".to_string()))?;
    return Ok(packages.codecs_of(id));
}

/// Load the package world-map and progress data matching one save file.
pub fn load_world_map_model(
    request: &WorldMapLoadRequest<'_>,
) -> Result<Option<WorldMapModel>, AppError>
{
    let install_root = request.install_root;
    let Some(mut checklist) = load_checklist(&request.save, install_root)? else
    {
        return Ok(None);
    };
    if let Some(counts) = request.counts
    {
        checklist.count_along(counts);
    }
    let report = checklist.report(request.marks);
    let beside_save = checklist.beside_save(&report, request.marks);
    let (annotated, progress) = (checklist.annotated, checklist.progress);
    let Some(used) = annotated.package.clone() else
    {
        return Ok(None);
    };
    let mut world_map = load_map_layout(&used.id, request.game_root, request.other_installs)?;
    let names = ItemFields::read(&progress, &annotated).names(&progress);
    let names = names.iter().map(String::as_str).collect();
    world_map.live.iter_mut().for_each(|program| return program.count_only(&names));
    let context = MarkerContext {
        package_id: &used.id,
        layout: &world_map,
        progress: &progress,
        report: &report,
        annotated: &annotated,
        codecs: &codecs_of_package(&used.id)?,
        install_root,
    };
    let (ground, roads, picture, icons) = std::thread::scope(|scope| {
        let roads = scope.spawn(|| return read_roads(&context));
        let picture = request.held_picture.is_none().then(|| return scope.spawn(|| return load_picture(&context)));
        let icons = scope.spawn(|| return load_icons(&context));
        return (read_ground(&context), answer_of(roads), picture.map(answer_of), answer_of(icons));
    });
    let Ground { mut markers, mut landmarks, mut notes } = ground;
    let icons = icons.unwrap_or_else(|reason| {
        notes.push(format!("No icons of the game: {}", own_words(&reason)));
        return Icons::new();
    });
    if let Some(spec) = world_map.icons.as_ref().filter(|_| return !icons.is_empty())
    {
        notes.extend(missing_icons(spec, &icons));
        for marker in &mut markers
        {
            let icon = spec.icon_of(&icons, &marker.category, &marker.item_id, marker.person.as_deref());
            marker.icon = icon.map(str::to_string);
        }
    }
    landmarks.roads = roads.unwrap_or_else(|reason| {
        notes.push(format!("No ways over the roads: {}", own_words(&reason)));
        return None;
    });
    let ground = Grounded { markers: &markers, landmarks: &landmarks };
    let players = player_places(&world_map.players, &annotated, &progress, &ground);
    let unmarkable = unmarkable_items(&progress, &annotated);
    let LoadedPicture { image, identity: image_source_identity } = picture.transpose().map(Option::unwrap_or_default).unwrap_or_else(|reason| {
        notes.push(format!("No map picture: {}", own_words(&reason)));
        return LoadedPicture::default();
    });
    let size = request.held_picture.or_else(|| return image.as_ref().map(|image| return [image.width, image.height]));
    if let Some(size) = size
    {
        match super::calibration::placed_on(request.game_root, size)
        {
            Ok(pairs) => apply_user_calibration(&mut world_map, &pairs),
            Err(reason) => notes.push(format!("The markers you placed were not used: {reason}")),
        }
        notes.extend(outside_picture(&world_map.transform, &markers, size));
    }
    world_map.notes.extend(notes);
    let mut model = WorldMapModel {
        package: used,
        layout: world_map,
        progress: report.clone(),
        gains: Gains::default(),
        markers,
        players,
        unmarkable,
        landmarks: Arc::new(landmarks),
        venues: Vec::new(),
        closed: Vec::new(),
        territories: None,
        explored: None,
        image,
        image_source_identity,
        icons: Arc::new(icons),
        beside_save,
    };
    model.read_overlays(&progress, &report, &annotated);
    model.begin_near_the_players();
    return Ok(Some(model));
}

/// Replace the package calibration with the user's saved pairs once at least
/// two have been recorded; a single pair is not enough to fit a transform.
/// Pairs that fit none leave the package's own in place.
pub fn apply_user_calibration(
    layout: &mut super::schema::WorldMapLayout,
    user_pairs: &[super::schema::CalibrationPoint],
)
{
    if user_pairs.len() < 2
    {
        return;
    }
    match MapTransform::from_pairs(user_pairs)
    {
        Ok(_) => layout.transform.calibration = user_pairs.to_vec(),
        Err(reason) => layout.notes.push(format!("The markers you placed were not used: {reason}")),
    }
}

/// The map data of the loaded package `package_id`, with the user's own map
/// file for the game folder on top. Where neither has a place, those come from
/// the user's map file in one of the `other_installs` of the same game.
pub fn load_map_layout(package_id: &str, game_root: &Path, other_installs: OtherInstalls<'_>) -> Result<WorldMapLayout, AppError>
{
    let mut layout = package_world_map(package_id)?;
    super::own_files::apply_own_files(game_root, other_installs, &mut layout);
    return Ok(layout);
}

/// The map data of the loaded package `package_id`.
fn package_world_map(package_id: &str) -> Result<WorldMapLayout, AppError>
{
    let packages = platform_packages()
        .ok_or_else(|| AppError::Usage("the package folders cannot be read".to_string()))?;
    let (record, path) = packages
        .records()
        .iter()
        .find(|record| record.id == package_id)
        .map(|record| (record, record.directory.join("world-map.toml")))
        .filter(|(_, path)| path.is_file())
        .ok_or_else(|| AppError::Usage(format!("package `{package_id}` has no world-map.toml")))?;
    let text = fs::read_to_string(&path)
        .map_err(|err| AppError::Usage(format!("read {}: {err}", path.display())))?;
    return parse_world_map(&text)
        .map_err(|err| record.file_problem(&err));
}

struct MarkerContext<'a>
{
    package_id: &'a str,
    layout: &'a WorldMapLayout,
    progress: &'a ProgressLayout,
    report: &'a ProgressReport,
    annotated: &'a AnnotatedLayout,
    codecs: &'a CodecSet,
    install_root: &'a Path,
}

/// The game's own marks that the package uses; none when it names none.
fn load_icons(context: &MarkerContext<'_>) -> Result<Icons, AppError>
{
    let spec = context.layout.icons.as_ref();
    return spec.map_or_else(|| return Ok(Icons::new()), |spec| return read_icons(spec, context.codecs, context.install_root));
}

/// The picture of the map as it was read.
#[derive(Default)]
struct LoadedPicture
{
    image: Option<MapImage>,
    /// The identity of the files it comes from.
    identity: Option<String>,
}

fn load_picture(context: &MarkerContext<'_>) -> Result<LoadedPicture, AppError>
{
    let (codec, grid, name) = match &context.layout.image
    {
        ImageSource::Codec { codec, grid, name } => (codec, grid, name),
        ImageSource::OwnerFile(Some(path)) =>
        {
            let (image, identity) = super::own_files::load_own_picture(path)?;
            return Ok(LoadedPicture { image: Some(image), identity: Some(identity), ..LoadedPicture::default() });
        }
        ImageSource::OwnerFile(None) =>
        {
            return Err(AppError::Usage(
                "this game's map needs a picture of yours in its `.sa-mod-manager\\map` folder".to_string(),
            ));
        }
    };
    let name = name.as_deref();
    let Some(image) = context.codecs.map_image(codec, context.install_root, *grid, name)? else
    {
        return Err(AppError::Usage(format!("codec `{codec}` gives none for this install")));
    };
    let identity = context.codecs.source_identity(codec, context.install_root, *grid, name)?;
    return Ok(LoadedPicture { image: Some(image), identity });
}

/// The places that the layers of a checklist name codecs for, by the codec, or why
/// there are none. One that several layers name is asked once.
fn read_codec_places<'l>(context: &MarkerContext<'_>, layers: &[&'l LayerSpec]) -> BTreeMap<&'l str, Result<Vec<MarkerPosition>, String>>
{
    let codec_of = |layer: &&'l LayerSpec| -> Option<&'l str> {
        return match &layer.positions
        {
            PositionSource::Codec(codec) => Some(codec),
            PositionSource::Own(_) | PositionSource::NoPositions(_) => None,
        };
    };
    let codecs: Vec<&str> = layers.iter().filter_map(codec_of).collect::<BTreeSet<_>>().into_iter().collect();
    let read = each_of(&codecs, |codec| {
        return read_positions(context, &PositionSource::Codec((*codec).to_string())).map_err(|reason| return own_words(&reason));
    });
    return codecs.into_iter().zip(read).collect();
}

/// One marker for every checklist item that has a layer. A layer whose
/// positions cannot be read keeps its markers and adds a note with the reason.
fn build_markers(context: &MarkerContext<'_>, heights: &mut PlaceHeights, notes: &mut Vec<String>) -> Vec<MapMarker>
{
    let mut markers = Vec::new();
    let category_of = |layer: &LayerSpec| return context.progress.categories.iter().find(|category| return category.id == layer.category);
    let listed: Vec<&LayerSpec> = context.layout.layers.iter().filter(|layer| return category_of(layer).is_some()).collect();
    let read = read_codec_places(context, &listed);
    read.values().flatten().for_each(|places| heights.take_in(places));
    for layer in &context.layout.layers
    {
        // Games that share a package and a map do not share every category.
        let Some(definition) = category_of(layer) else
        {
            let is_own = matches!(layer.positions, PositionSource::Own(_));
            if is_own && !package_has_category(context.package_id, context.codecs, context.install_root, &layer.category)
            {
                notes.push(super::own_files::unknown_category_note(&layer.category));
            }
            continue;
        };
        let ids: Vec<&str> = definition.items.iter().map(|item| item.id.as_str()).collect();
        let names: Vec<&str> = definition.items.iter().map(|item| return item.name.as_str()).collect();
        let place_from = |positions: Vec<MarkerPosition>| -> (ItemPlaces, Vec<Option<NumberedPlaces>>) {
            let positions = layer.ids.places(definition, positions);
            let numbered = layer.chosen_by.as_ref().map(|chosen_by| return NumberedPlaces::of_items(chosen_by, &ids, &positions, layer.is_shared)).unwrap_or_default();
            return (place_items(&ids, &names, &positions, layer.is_shared), numbered);
        };
        let (places, numbered) = match &layer.positions
        {
            PositionSource::NoPositions(reason) => (ItemPlaces::unknown(reason.clone()), Vec::new()),
            PositionSource::Own(positions) => place_from(positions.clone()),
            PositionSource::Codec(codec) =>
            {
                match read.get(codec.as_str())
                {
                    Some(Ok(positions)) => place_from(positions.clone()),
                    Some(Err(reason)) => (ItemPlaces::unknown(reason.clone()), Vec::new()),
                    None => (ItemPlaces::unknown(format!("codec `{codec}` gives no positions")), Vec::new()),
                }
            }
        };
        if let Some(reason) = places.gap
        {
            notes.push(format!("{}: {reason}", definition.name));
        }
        for (index, item) in definition.items.iter().enumerate()
        {
            let place = places.places.get(index).and_then(Option::as_ref);
            let mut marker = MapMarker {
                world: place.map(|place| return place.world),
                others: place
                    .iter()
                    .flat_map(|place| return &place.others)
                    .map(|(world, end)| return StartPlace { world: *world, area: None, region: None, end: *end })
                    .collect(),
                end: place.and_then(|place| return place.end),
                numbered: numbered.get(index).cloned().flatten().map(Arc::new),
                ..MapMarker::of_item(context.package_id, &layer.category, item)
            };
            marker.restate(context.progress, context.report);
            markers.push(marker);
        }
    }
    let has_layer = |id: &str| return context.layout.layers.iter().any(|layer| return layer.category == id);
    let without: Vec<&str> =
        context.progress.categories.iter().filter(|category| return !has_layer(&category.id)).map(|category| return category.name.as_str()).collect();
    // Only worth saying beside some place: a map with no place at all is told
    // why by its package's `no_markers` note.
    if !without.is_empty() && markers.iter().any(|marker| return marker.world.is_some())
    {
        notes.push(format!("On the checklist, without places on the map: {}", without.join(", ")));
    }
    return markers;
}

/// Whether any checklist of the package has the category, also when that of this
/// save has not.
pub(super) fn package_has_category(package_id: &str, codecs: &CodecSet, install_root: &Path, category: &str) -> bool
{
    let packages = platform_packages();
    let record = packages.as_ref().and_then(|packages| return packages.records().iter().find(|record| return record.id == package_id));
    let text = record.and_then(|record| return fs::read_to_string(record.directory.join("progress.toml")).ok());
    let checklist = text.and_then(|text| return parse_progress_with_codecs(&text, Some(codecs), Some(install_root)).ok());
    return checklist.is_some_and(|checklist| return checklist.categories.iter().any(|known| return known.id == category));
}

fn read_districts(context: &MarkerContext<'_>) -> Result<Districts, AppError>
{
    let mut areas = match &context.layout.areas
    {
        None => return Ok(Districts::default()),
        Some(AreaSource::Own(areas)) => areas.clone(),
        Some(AreaSource::Codec(codec)) => read_areas(context, codec)?,
    };
    for area in areas.iter_mut().filter(|area| return area.region.is_none())
    {
        let region = context.layout.regions.iter().find(|region| return region.districts.contains(&area.name));
        area.region = region.map(|region| return region.name.clone());
    }
    return Ok(Districts::new(areas));
}

/// What the game's own files say: where the items are, and in which district.
struct Ground
{
    markers: Vec<MapMarker>,
    landmarks: Landmarks,
    notes: Vec<String>,
}

/// What a place of a save is looked up in.
#[derive(Debug, Default)]
pub struct Landmarks
{
    pub(super) districts: Districts,
    /// The doors by the codec that gives them, in the order of their numbers.
    pub(super) doors: BTreeMap<String, Vec<MarkerPosition>>,
    /// Every area that is closed at some point, or always.
    pub closed: Vec<Arc<ClosedArea>>,
    /// The outlines of the gang territories, by the category and the ids of their items.
    pub(super) turf: BTreeMap<String, Vec<NamedArea>>,
    /// The outlines of the parts of the city that can be explored, in the same way.
    pub(super) quarters: Vec<NamedArea>,
    pub(super) roads: Option<RoadNetwork>,
    /// Places that are no items but serve some.
    pub useful_places: Vec<UsefulPlaces>,
    /// How high all of these lie, where the game files say so.
    pub heights: PlaceHeights,
}

fn read_ground(context: &MarkerContext<'_>) -> Ground
{
    let mut notes = Vec::new();
    let mut heights = PlaceHeights::default();
    let mut markers = build_markers(context, &mut heights, &mut notes);
    let districts = read_districts(context).unwrap_or_else(|reason| {
        notes.push(format!("No names of districts: {}", own_words(&reason)));
        return Districts::default();
    });
    for marker in &mut markers
    {
        let around = |world: [f64; 2]| return (districts.name_at(world).map(str::to_string), districts.region_at(world).map(str::to_string));
        (marker.area, marker.region) = marker.world.map(around).unwrap_or_default();
        let is_outside = marker.area.is_none();
        marker.beside = marker.world.filter(|_| return is_outside && !says_where_it_is(&marker.item_name)).and_then(|world| return districts.beside(world)).map(str::to_string);
        for other in &mut marker.others
        {
            (other.area, other.region) = around(other.world);
        }
        for start in marker.numbered.as_mut().and_then(Arc::get_mut).into_iter().flat_map(NumberedPlaces::starts_mut)
        {
            (start.area, start.region) = around(start.world);
        }
        marker.go_to_its_place(PlaceNumbers { steps: &context.report.steps, annotated: context.annotated });
    }
    let lost = markers.iter().filter(|marker| return marker.numbered.is_some() && marker.world.is_none());
    let lost: Vec<&str> = lost.map(|marker| return marker.item_name.as_str()).collect();
    if !lost.is_empty()
    {
        notes.push(format!("The save does not say at which of their places these are: {}", first_names(&lost)));
    }
    let mut doors = BTreeMap::new();
    for door in context.layout.players.iter().filter_map(|player| return player.inside.as_ref())
    {
        match read_positions(context, &PositionSource::Codec(door.codec.clone()))
        {
            Ok(positions) =>
            {
                doors.insert(door.codec.clone(), positions);
            }
            Err(reason) => notes.push(format!("A save made indoors shows no door: {reason}")),
        }
    }
    let closed = read_closed(context, &districts, &mut notes);
    let mut outlines_by = |codec: &str, whose: &str| {
        return read_areas(context, codec).unwrap_or_else(|reason| {
            notes.push(format!("No borders of the {whose}: {}", own_words(&reason)));
            return Vec::new();
        });
    };
    let turf_codec = context.layout.territories.as_ref().map(|spec| return spec.codec.as_str());
    let turf = turf_codec.map(|codec| return outlines_by(codec, "gang territories")).unwrap_or_default();
    let quarters = match context.layout.explored.as_ref().and_then(ExploredSpec::codec)
    {
        // The same outlines are read from the game once.
        codec if codec.is_some() && codec == turf_codec => turf.clone(),
        Some(codec) => outlines_by(codec, "parts of the city to explore"),
        None => Vec::new(),
    };
    let category = |id: &str| return context.progress.categories.iter().find(|category| return category.id == id);
    let turf = context.layout.territories.iter().flat_map(|spec| {
        return spec.categories.iter().map(|id| return (id.clone(), spec.ids.borders(category(id), turf.clone())));
    });
    let turf = turf.collect();
    let quarters = match &context.layout.explored
    {
        Some(spec) => spec.ids().borders(spec.category().and_then(category), quarters),
        None => quarters,
    };
    let useful_places = read_useful_places(context, &mut heights, &mut notes);
    let landmarks = Landmarks { districts, doors, closed, turf, quarters, roads: None, useful_places, heights };
    return Ground { markers, landmarks, notes };
}

/// The places that serve items of this checklist. Those that cannot be read are left
/// out with a note.
fn read_useful_places(context: &MarkerContext<'_>, heights: &mut PlaceHeights, notes: &mut Vec<String>) -> Vec<UsefulPlaces>
{
    let wanted: Vec<&UsefulPlacesSpec> = context.layout.useful_places.iter().filter(|spec| return spec.belongs_to(context.progress)).collect();
    // One codec gives the places of many kinds, and is asked once.
    let asked = |spec: &UsefulPlacesSpec| return spec.own.is_empty();
    let codecs: BTreeSet<&str> = wanted.iter().filter(|spec| return asked(spec)).filter_map(|spec| return spec.codec.as_deref()).collect();
    let codecs: Vec<&str> = codecs.into_iter().collect();
    let read = each_of(&codecs, |codec| return read_positions(context, &PositionSource::Codec((*codec).to_string())));
    let read: BTreeMap<&str, Result<Vec<MarkerPosition>, AppError>> = codecs.iter().copied().zip(read).collect();
    read.values().flatten().for_each(|places| heights.take_in(places));
    let mut found = Vec::new();
    for spec in wanted
    {
        if !asked(spec)
        {
            found.push(UsefulPlaces { spec: spec.clone(), places: spec.own.clone() });
            continue;
        }
        match spec.codec.as_deref().and_then(|codec| return read.get(codec))
        {
            Some(Ok(positions)) => found.push(UsefulPlaces { spec: spec.clone(), places: spec.places(positions) }),
            Some(Err(reason)) => notes.push(format!("{}: {}", spec.name, own_words(reason))),
            None => {}
        }
    }
    return found;
}

/// The closed areas of the map. What another story of the package opens or closes
/// is left out, and with a note one that cannot be read.
fn read_closed(context: &MarkerContext<'_>, districts: &Districts, notes: &mut Vec<String>) -> Vec<Arc<ClosedArea>>
{
    let is_listed = |category: &String| return context.progress.categories.iter().any(|known| return known.id == *category);
    let mut areas_of: BTreeMap<&str, Vec<NamedArea>> = BTreeMap::new();
    let mut closed = Vec::new();
    for spec in context.layout.closed.iter().filter(|spec| return spec.categories().all(is_listed))
    {
        match closed_outlines(context, spec, districts, &mut areas_of).and_then(|outlines| return closed_area(context, spec, outlines))
        {
            Ok(area) => closed.push(Arc::new(area)),
            Err(reason) => notes.push(format!("Not marked as closed: {}: {reason}", spec.name)),
        }
    }
    return closed;
}

/// The lines around a closed area: those its codec gives, or those of the
/// district or the region of the map that has its name. `areas_of` keeps what a
/// codec has given for the next one.
fn closed_outlines<'s>(
    context: &MarkerContext<'s>,
    spec: &'s ClosedSpec,
    districts: &Districts,
    areas_of: &mut BTreeMap<&'s str, Vec<NamedArea>>,
) -> Result<Vec<Vec<[f64; 2]>>, AppError>
{
    let Some(codec) = spec.codec.as_deref() else
    {
        let ground = districts.ground_of(&spec.area);
        return ground.map(|ground| return ground.outer_lines()).ok_or_else(|| return AppError::Usage(format!("the map has no area `{}`", spec.area)));
    };
    if !areas_of.contains_key(codec)
    {
        areas_of.insert(codec, read_areas(context, codec)?);
    }
    let named = areas_of.get(codec).into_iter().flatten().filter(|area| return area.name == spec.area);
    let outlines: Vec<_> = named.map(|area| return area.outline.clone()).collect();
    return if outlines.is_empty()
    {
        Err(AppError::Usage(format!("codec `{codec}` gives no area `{}`", spec.area)))
    }
    else
    {
        Ok(outlines)
    };
}

fn closed_area(context: &MarkerContext<'_>, spec: &ClosedSpec, outlines: Vec<Vec<[f64; 2]>>) -> Result<ClosedArea, AppError>
{
    let named = |(category, item): &(String, String)| {
        let items = context.progress.categories.iter().filter(|known| return known.id == *category).flat_map(|known| return &known.items);
        let known = items.into_iter().find(|known| return known.id == *item);
        let known = known.ok_or_else(|| return AppError::Usage(format!("the checklist has no item `{category}/{item}`")))?;
        return Ok::<_, AppError>(Opening { category: category.clone(), item: item.clone(), name: known.name.clone() });
    };
    let barriers = match &spec.barriers
    {
        None => Vec::new(),
        Some(codec) => read_positions(context, &PositionSource::Codec(codec.clone()))?,
    };
    return Ok(ClosedArea {
        name: spec.name.clone(),
        danger: ClosedArea::danger_of(spec.stars, spec.is_barred),
        stars: spec.stars,
        after: spec.after.as_ref().map(named).transpose()?,
        until: spec.until.as_ref().map(named).transpose()?,
        effect: spec.effect.clone(),
        note: spec.note.clone(),
        outlines,
        barriers: barriers.into_iter().map(|barrier| return barrier.world).collect(),
    });
}

/// The roads, when the map has any. Only the map itself plans ways over them.
fn read_roads(context: &MarkerContext<'_>) -> Result<Option<RoadNetwork>, AppError>
{
    let Some(spec) = &context.layout.routes.roads else
    {
        return Ok(None);
    };
    let roads = context
        .codecs
        .roads(&spec.codec, context.install_root)?
        .ok_or_else(|| return AppError::Usage(format!("codec `{}` gives none", spec.codec)))?;
    return Ok(Some(RoadNetwork::new(roads, spec.speeds)));
}

fn read_areas(context: &MarkerContext<'_>, codec: &str) -> Result<Vec<NamedArea>, AppError>
{
    return context
        .codecs
        .areas(codec, context.install_root)?
        .ok_or_else(|| return AppError::Usage(format!("codec `{codec}` gives none")));
}

/// The places of a map that a save's own places are looked up in.
#[derive(Clone, Copy)]
pub struct Grounded<'a>
{
    pub markers: &'a [MapMarker],
    pub landmarks: &'a Landmarks,
}

/// Where the save says the player is, the character that is played first. One
/// the save has no place for, or has at the very origin, was not in the world yet
/// and is left out.
pub fn player_places(
    players: &[PlayerSpec],
    annotated: &AnnotatedLayout,
    progress: &ProgressLayout,
    ground: &Grounded<'_>,
) -> Vec<PlayerPlace>
{
    let number = |path: &str| {
        return annotated
            .fields
            .iter()
            .find(|field| return field.path == path)
            .and_then(|field| return field.value.as_f64())
            .filter(|number| return number.is_finite());
    };
    let door = |player: &PlayerSpec| {
        let inside = player.inside.as_ref()?;
        let number = annotated.fields.iter().find(|field| return field.path == inside.field)?.value.as_u64()?;
        let doors = ground.landmarks.doors.get(&inside.codec)?;
        return doors.get(usize::try_from(number).ok()?).map(|door| return door.world);
    };
    let place = |player: &PlayerSpec| {
        return Some(match &player.at
        {
            PlayerAt::Position([across, along]) => [number(across)?, number(along)?],
            PlayerAt::Item { category, array, index } =>
            {
                let record = format!("{array}[{}]", number(index)?);
                let items = ItemFields::read(progress, annotated);
                let item = items.at(&record).iter().find(|item| return item.category_id == *category)?;
                let marker = ground
                    .markers
                    .iter()
                    .find(|marker| return marker.category == *category && marker.item_id == item.id);
                marker?.world?
            }
        });
    };
    let is_played = |player: &PlayerSpec| {
        let Some((field, value)) = &player.played else
        {
            return false;
        };
        let field = annotated.fields.iter().find(|known| return known.path == *field);
        return field.and_then(|field| return field.value.as_i64()) == Some(*value);
    };
    let (played, others): (Vec<&PlayerSpec>, Vec<&PlayerSpec>) = players.iter().partition(|player| return is_played(player));
    return played
        .into_iter()
        .chain(others)
        .filter_map(|player| {
            let is_told = |world: &[f64; 2]| return world.iter().any(|number| return number.abs() > f64::EPSILON);
            let known = door(player).or_else(|| return place(player)).filter(is_told);
            let home = || return player.home.as_ref().and_then(|[across, along]| return Some([number(across)?, number(along)?]));
            let world = known.or_else(home).filter(is_told)?;
            let area = ground.landmarks.districts.name_at(world).map(str::to_string);
            let is_start = matches!(player.at, PlayerAt::Item { .. });
            let is_played = player.played.is_none() || is_played(player);
            return Some(PlayerPlace { name: player.name.clone(), world, area, is_start, is_home: known.is_none(), is_played, is_live: false });
        })
        .collect();
}

/// Where the items of a checklist are, for a list of them without the map.
#[derive(Clone, Debug, Default)]
pub struct ChecklistPlaces
{
    pub(super) markers: Vec<MapMarker>,
    landmarks: Arc<Landmarks>,
    pub(super) players: Vec<PlayerSpec>,
}

/// What the places of one checklist are read from.
pub struct ChecklistPlacesRequest<'a>
{
    pub package_id: &'a str,
    pub progress: &'a ProgressLayout,
    pub report: &'a ProgressReport,
    pub annotated: &'a AnnotatedLayout,
    pub game_root: &'a Path,
    /// For a map without places: see [`load_map_layout`].
    pub other_installs: OtherInstalls<'a>,
    pub install_root: &'a Path,
}

impl ChecklistPlaces
{
    pub fn load(request: &ChecklistPlacesRequest<'_>) -> Result<Self, AppError>
    {
        let layout = load_map_layout(request.package_id, request.game_root, request.other_installs)?;
        let ground = read_ground(&MarkerContext {
            package_id: request.package_id,
            layout: &layout,
            progress: request.progress,
            report: request.report,
            annotated: request.annotated,
            codecs: &codecs_of_package(request.package_id)?,
            install_root: request.install_root,
        });
        return Ok(Self { markers: ground.markers, landmarks: Arc::new(ground.landmarks), players: layout.players });
    }

    /// The nearest place of each kind that the map lists for itself, such as the shops of one
    /// name: that name, the district, and how far it is from the nearest of these players.
    pub fn nearest_venues(&self, players: &[PlayerPlace]) -> Vec<(String, Option<String>, f64)>
    {
        let away = |world: [f64; 2]| return players.iter().map(|player| return distance(player.world, world)).min_by(f64::total_cmp);
        let listed = self.landmarks.useful_places.iter().filter(|kind| return kind.spec.listed_under.is_some());
        let nearest = listed.filter_map(|kind| {
            let places = kind.places.iter().filter_map(|place| return Some((away(place.world)?, place.world)));
            let (distance, world) = places.min_by(|(one, _), (other, _)| return one.total_cmp(other))?;
            return Some((kind.spec.name.clone(), self.landmarks.districts.name_at(world).map(str::to_string), distance));
        });
        return nearest.collect();
    }

    /// The items that can have a place, by category and item. One that is not
    /// always at the same place stands where the save has it that was read first.
    pub fn by_item(&self) -> BTreeMap<(&str, &str), &MapMarker>
    {
        return self
            .markers
            .iter()
            .filter(|marker| return marker.world.is_some() || marker.numbered.is_some())
            .map(|marker| return ((marker.category.as_str(), marker.item_id.as_str()), marker))
            .collect();
    }

    /// Where the player goes on in one save.
    pub fn players(&self, progress: &ProgressLayout, annotated: &AnnotatedLayout) -> Vec<PlayerPlace>
    {
        let ground = Grounded { markers: &self.markers, landmarks: &self.landmarks };
        return player_places(&self.players, annotated, progress, &ground);
    }
}

fn read_positions(
    context: &MarkerContext<'_>,
    source: &PositionSource,
) -> Result<Vec<MarkerPosition>, AppError>
{
    let codec = match source
    {
        PositionSource::Codec(codec) => codec,
        PositionSource::Own(places) => return Ok(places.clone()),
        PositionSource::NoPositions(_) => return Ok(Vec::new()),
    };
    return context
        .codecs
        .marker_positions(codec, context.install_root)?
        .ok_or_else(|| AppError::Usage(format!("codec `{codec}` gives no positions")));
}

/// The markers whose place the picture does not show, such as islands beyond
/// the edge of the game's own map.
pub(super) fn outside_picture(
    transform: &TransformSpec,
    markers: &[MapMarker],
    [width, height]: [u32; 2],
) -> Option<String>
{
    let [width, height] = [f64::from(width), f64::from(height)];
    let transform = MapTransform::fit(transform, width, height).ok()?;
    let outside: Vec<&str> = markers
        .iter()
        .filter(|marker| {
            return marker.world.is_some_and(|world| {
                let [x, y] = transform.world_to_pixel(world);
                return !(0.0..=width).contains(&x) || !(0.0..=height).contains(&y);
            });
        })
        .map(|marker| marker.item_name.as_str())
        .collect();
    if outside.is_empty()
    {
        return None;
    }
    return Some(format!(
        "{} marker(s) lie beyond the edge of the map picture ({})",
        outside.len(),
        first_names(&outside)
    ));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::progress::{evaluate_progress, parse_progress};
    use crate::save_layout::parse_save_layout;

    const SAVE: &str = r#"
[[format]]
id = "demo"
match = { size = 1 }
endian = "little"

[[format.field]]
path = "done"
at = 0
type = "u8"
"#;

    const CHECKLIST: &str = r#"
[[category]]
id = "photos"
name = "Wildlife photographs"
items = { count = 2, id_format = "photo-{}", name_format = "Photo {n}" }
state = { field = "done", equals = 1 }

[[category]]
id = "skills"
name = "Skills"
items = { count = 1, id_format = "skill-{}", name_format = "Skill {n}" }
state = { field = "done", equals = 1 }
"#;

    const MAP: &str = r#"
no_markers = "The places are in the scripts."

[image]
source = { owner_file = true }

[transform]
image_y_down = true
world_min = [-10.0, -10.0]
world_max = [10.0, 10.0]

[[layer]]
category = "photos"
no_positions = "the animals roam the whole country"
"#;

    #[test]
    fn a_category_without_positions_is_listed_with_its_items_and_the_reason()
    {
        let layout = parse_world_map(MAP).expect("the map parses");
        let save = parse_save_layout(SAVE).expect("the save layout parses");
        let annotated = save.match_file("slot", 1).expect("the format matches").interpret(&[0]).expect("the save is read");
        let progress = parse_progress(CHECKLIST).expect("the checklist parses");
        let report = evaluate_progress(&progress, &annotated, &Default::default());
        let codecs = CodecSet::default();
        let context = MarkerContext {
            package_id: "demo",
            layout: &layout,
            progress: &progress,
            report: &report,
            annotated: &annotated,
            codecs: &codecs,
            install_root: Path::new("."),
        };
        let mut notes = Vec::new();
        let markers = build_markers(&context, &mut PlaceHeights::default(), &mut notes);
        let listed: Vec<(&str, &str, Option<[f64; 2]>)> =
            markers.iter().map(|marker| return (marker.category.as_str(), marker.item_name.as_str(), marker.world)).collect();
        assert_eq!(listed, [("photos", "Photo 1", None), ("photos", "Photo 2", None)], "the category is listed and has no place");
        assert_eq!(notes, ["Wildlife photographs: the animals roam the whole country"]);
        assert!(layout.notes.iter().any(|note| return note.contains("The places are in the scripts.")));
        let counts = WorldMapModel {
            beside_save: None,
            package: UsedPackage { id: "demo".to_string(), version: "1".to_string(), content_identity: "sha256:0".to_string() },
            layout,
            progress: report,
            gains: Default::default(),
            markers,
            players: Vec::new(),
            unmarkable: Default::default(),
            landmarks: Default::default(),
            venues: Vec::new(),
            closed: Vec::new(),
            territories: None,
            explored: None,
            image: None,
            image_source_identity: None,
            icons: Default::default(),
        };
        assert_eq!(counts.category_counts(), [("photos", 2, 0, 2)], "a category with no layer is still left out");
    }

    #[test]
    fn a_category_marked_by_hand_is_listed_unknown_and_takes_places_from_the_users_map_file()
    {
        use crate::progress::ManualMarks;
        let checklist = r#"
[[category]]
id = "packages"
name = "Hidden packages"
state = { by_hand = true }
mark = { never = "the save does not record the hidden packages, so they are marked by hand", by_hand = "note" }
item = [
    { id = "one", name = "$12,000, sunken wreck 1" },
    { id = "two", name = "$25,000, Altruist Camp 1" },
]
"#;
        let map = r#"
no_markers = "The places are in the scripts."

[image]
source = { owner_file = true }

[transform]
image_y_down = true
world_min = [-10.0, -10.0]
world_max = [10.0, 10.0]

[[layer]]
category = "packages"
no_positions = "the places of the briefcases are in the game's scripts"
"#;
        let save = parse_save_layout(SAVE).expect("the save layout parses");
        let annotated = save.match_file("slot", 1).expect("the format matches").interpret(&[0]).expect("the save is read");
        let progress = parse_progress(checklist).expect("the checklist parses");
        let mut layout = parse_world_map(map).expect("the map parses");
        let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |duration| return duration.as_millis());
        let root = env::temp_dir().join(format!("sa-mod-manager-by-hand-map-{}-{millis}", std::process::id()));
        let path = crate::world_map::own_files::own_map_path(&root);
        fs::create_dir_all(path.parent().expect("the map file has a folder")).expect("create the map folder");
        fs::write(
            &path,
            "[[layer]]\ncategory = \"packages\"\nplaces = { \"one\" = [1.0, 2.0], \"two\" = [3.0, 4.0] }\n",
        )
        .expect("write the map file");
        crate::world_map::own_files::apply_own_files(&root, &|_| return Vec::new(), &mut layout);

        let mut marks = ManualMarks::default();
        marks.mark("packages", "one", true);
        let report = evaluate_progress(&progress, &annotated, &marks);
        let codecs = CodecSet::default();
        let context = MarkerContext {
            package_id: "demo",
            layout: &layout,
            progress: &progress,
            report: &report,
            annotated: &annotated,
            codecs: &codecs,
            install_root: Path::new("."),
        };
        let mut notes = Vec::new();
        let markers = build_markers(&context, &mut PlaceHeights::default(), &mut notes);
        let listed: Vec<(&str, Option<[f64; 2]>, MarkerState)> =
            markers.iter().map(|marker| return (marker.item_id.as_str(), marker.world, marker.state)).collect();
        assert_eq!(
            listed,
            [("one", Some([1.0, 2.0]), MarkerState::Done), ("two", Some([3.0, 4.0]), MarkerState::Unknown)],
            "the markers stand where the user's map file puts them, and the marks are by hand"
        );
        assert!(notes.is_empty(), "{notes:?}");
        let _ = fs::remove_dir_all(root);
    }
}
