//! The Map view's state: the loaded map, which markers are in sight, the
//! selected one, where the camera looks, and the user's calibration.

use eframe::egui::{self, vec2};
use super::{BTreeMap, BTreeSet, Path, PathBuf};
use super::completion_panel::{Checklist, no_package_reads, package_file};
use super::game_icons::IconSource;
use super::map_camera::{Glide, MapCamera};
use super::map_closed::{ClosedShape, closed_shapes};
use super::map_overlays::{TurfShape, UnseenGround, turf_shapes, unseen_ground};
use super::map_picture::MapPicture;
use super::map_pins::PinBoard;
use super::map_route::MapRoute;
use super::ground_thumbnails::GroundThumbnails;
use super::land_area::{LandArea, LandSearch};
use super::other_lands::OtherLands;
use super::flight::Flight;
use super::map_satellite::{SatelliteView, WorldAsked};
use super::outlined_area::{Approach, OutlinedArea};
use super::panel_load::PanelLoad;
use super::save_source::{SaveLabel, SaveRequest, SaveSource};
use crate::capabilities::progress::{ManualMarks, ProgressLayout, SaveToCheck};
use crate::capabilities::search_words::SearchWords;
use crate::capabilities::world_map::model::{WorldMapLoadRequest, apply_user_calibration};
use crate::capabilities::world_map::schema::CalibrationPoint;
use crate::capabilities::world_map::transform::MapTransform;
use crate::capabilities::world_map::{
    Danger, Grounded, MapMarker, PlayerPlace, PlaceNumbers, WorldMapModel, calibration, load_world_map_model, nearest_player,
    player_places,
};
use crate::capabilities::world_map::pins::Hiding;
use crate::capabilities::world_map::route::{StopOrder, Travel};
use crate::workspace::other_installs_with;
use std::sync::{Arc, OnceLock};

mod changes;
mod live_player;
mod planning;
mod session_view;
mod shown_way;
mod sharpening;
mod venues;

pub(crate) use self::changes::{MapChanges, News};
pub(crate) use self::shown_way::ShownWay;
#[cfg(test)]
pub(crate) use self::session_view::sample_sessions;
pub(crate) use self::session_view::SessionView;
use self::live_player::LiveState;
pub(crate) use self::live_player::LiveMark;
pub(crate) use self::venues::VenueKind;
#[cfg(test)]
pub(crate) use self::venues::tests::{sample_doors, sample_venues};
use self::sharpening::{LateShapes, Shapes, Sharpening};

/// How close a marker opened from a link or the list is shown.
const MARKER_ZOOM: f32 = 3.0;

/// The closest zoom for the way to a stop, which may be a few steps long, and the
/// least room on the map to show one in.
const WAY_ZOOM: f32 = 8.0;
const LEAST_ROOM_FOR_WAY: f32 = 90.0;

/// How close a district is shown, however small it is.
const DISTRICT_ZOOM: f32 = 6.0;

const WHOLE_PICTURE: egui::Rect = egui::Rect { min: egui::Pos2::ZERO, max: egui::pos2(1.0, 1.0) };

/// The parts of a marker link: package, category and item.
const LINK_PARTS: usize = 3;

/// A marker by what it marks. It stays the same marker when a filter hides
/// others or the save is read again, where a position in a list does not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MarkerKey
{
    pub(crate) category: String,
    pub(crate) item: String,
}

impl MarkerKey
{
    pub(crate) fn of(marker: &MapMarker) -> Self
    {
        return Self {
            category: marker.category.clone(),
            item: marker.item_id.clone(),
        };
    }

    pub(crate) fn is(&self, marker: &MapMarker) -> bool
    {
        return marker.category == self.category && marker.item_id == self.item;
    }
}

/// The name of a district on the picture, 0 to 1 on both axes.
pub(crate) struct DistrictLabel
{
    pub(crate) name: String,
    pub(crate) middle: egui::Pos2,
    pub(crate) size: egui::Vec2,
    /// A city, a county or a borough, and no part of one.
    pub(crate) is_region: bool,
}

/// Whether the player is hunted at a place, or cannot even get there.
fn is_closed_at(map: &ShownMap, world: [f64; 2]) -> bool
{
    return map.model.closed_at(world).is_some_and(|area| return area.danger >= Danger::Police);
}

/// Where the map goes while its places are compared: beside the card, and back after it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum LandView
{
    #[default]
    AsItWas,
    Wanted { before: MapCamera },
    Shown { before: MapCamera, moved: MapCamera },
}

/// What the list beside the map shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MapListing
{
    #[default]
    Categories,
    Markers,
    /// The stops of the planned route.
    Stops,
    /// The places the user marked.
    Pins,
    /// What the user hid.
    Hidden,
    /// The places that the package lists for themselves, such as the shops.
    Places,
}

/// One loaded map. The model's image is taken out: the picture holds it.
#[derive(Clone)]
pub(crate) struct ShownMap
{
    /// Tells this map from another one that was read or made from it, so what was worked out
    /// from it can be kept while it stays the same.
    identity: u64,
    pub(crate) save: SaveLabel,
    pub(crate) model: WorldMapModel,
    pub(crate) picture: Option<Arc<MapPicture>>,
    transform: Option<MapTransform>,
    /// Where the names of the districts go, the largest district first.
    pub(crate) districts: Arc<Vec<DistrictLabel>>,
    /// The part of the picture the districts and the markers are on, 0 to 1 on
    /// both axes.
    land: egui::Rect,
    /// What is closed in this save, as it lies on the picture.
    pub(crate) closed: Arc<Vec<ClosedShape>>,
    /// Who holds which part of the city, in the same way.
    pub(crate) turf: Arc<Vec<TurfShape>>,
    pub(crate) unseen: Arc<UnseenGround>,
    /// See [`ShownMap::boundaries`]. They stay the same in every save.
    pub(super) all_boundaries: Arc<OnceLock<Vec<OutlinedArea>>>,
    /// See [`ShownMap::land_area`]. It stays the same in every save too.
    pub(super) land_search: Arc<LandSearch>,
    /// The folder the image and the positions were read from.
    files_root: PathBuf,
    /// The game's own icons for what is on the map.
    pub(crate) icons: Option<Arc<IconSource>>,
    /// What makes the picture sharp, when that takes longer than the rest.
    late_shapes: Option<LateShapes>,
    /// Where the save has the players, while the running game says where they are.
    saved_players: Option<Vec<PlayerPlace>>,
    /// The shops as stops of a route.
    shop_stops: Arc<Vec<MapMarker>>,
    /// How high something lies, by its place on the picture.
    heights: Arc<BTreeMap<[u32; 2], f32>>,
}

/// The menus on the card of a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CardMenu
{
    /// How the place is drawn on the map.
    Hiding,
    /// What is seldom asked for.
    More,
}

impl CardMenu
{
    pub(crate) fn id(self) -> egui::Id
    {
        return egui::Id::new(("map_card_menu", self == Self::More));
    }
}

/// The next number that tells a map from every map before it.
fn next_identity() -> u64
{
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    return NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

impl ShownMap
{
    /// This part of the picture with the land around it, no closer than
    /// `closest`, or all of the land.
    pub(crate) fn view_around(&self, canvas: egui::Rect, part: Option<egui::Rect>, closest: f32) -> Option<MapCamera>
    {
        return self.view_in((canvas, canvas), part, closest);
    }

    /// The same in the `room` that other things leave of the canvas.
    pub(crate) fn view_in(&self, (room, canvas): (egui::Rect, egui::Rect), part: Option<egui::Rect>, closest: f32) -> Option<MapCamera>
    {
        let picture = self.picture_size()?;
        let Some(part) = part else
        {
            return Some(MapCamera::on_land(canvas, picture, self.land));
        };
        let mut camera = MapCamera::default();
        camera.show_part_in(room, canvas, picture, part, closest);
        // Slid over the land, a part beside other things would come to lie under them.
        return Some(if room == canvas { camera.slid_over(canvas, picture, self.land) } else { camera });
    }

    /// Whether the world itself can be shown instead of the picture.
    pub(crate) fn has_world(&self) -> bool
    {
        return self.picture.is_some() && self.model.layout.satellite.is_some();
    }

    /// The world under this map; none for a game whose world cannot be painted.
    pub(super) fn world_asked(&self) -> Option<WorldAsked>
    {
        let source = self.model.layout.satellite.clone()?;
        let size = picture_size(self.picture.as_ref()?);
        return Some(WorldAsked { package: self.model.package.id.clone(), source, files_root: self.files_root.clone(), size });
    }

    /// The part of the picture that has land, 0 to 1 on both axes.
    pub(crate) fn land(&self) -> egui::Rect
    {
        return self.land;
    }

    pub(crate) fn picture_size(&self) -> Option<egui::Vec2>
    {
        let [width, height] = self.picture.as_ref()?.size();
        // cast: allow a picture side is far below what an f32 holds exactly
        return Some(egui::vec2(width as f32, height as f32));
    }

    /// Read the save, and of the map what `kept` does not already hold: the
    /// picture and the positions come from the game's files, not from the save,
    /// and reading them takes far longer.
    pub(super) fn read(request: &SaveRequest, marks: &ManualMarks, kept: Option<&Self>) -> Result<Self, String>
    {
        let files_root = crate::workspace::active_environment_root(&request.install_root);
        let mut held_picture = None;
        if let Some(kept) = kept.filter(|kept| return kept.files_root == files_root)
        {
            let checklist = Checklist::read(request, marks)?;
            if checklist.report.package.as_ref() == Some(&kept.model.package)
            {
                if kept.marks_the_items_of(&checklist.data.progress)
                {
                    return Ok(kept.with_checklist(checklist));
                }
                held_picture = kept.picture.clone();
            }
        }
        let opened = request.read()?;
        let beside = |name: &str| return opened.read_beside(name);
        let loaded = load_world_map_model(&WorldMapLoadRequest {
            save: SaveToCheck { path: &opened.label.path, bytes: &opened.bytes, beside: &beside },
            game_root: &request.install_root,
            other_installs: &|file| return other_installs_with(&request.install_root, file),
            install_root: &files_root,
            marks,
            held_picture: held_picture.as_ref().map(|picture| return picture_size(picture)),
            counts: request.counts(),
        });
        let mut model = match loaded
        {
            Ok(Some(model)) => model,
            Ok(None) => return Err(no_package_reads(&opened)),
            Err(err) => return Err(explain_missing_map(request, marks).unwrap_or_else(|| return err.to_string())),
        };
        let mut late_shapes = None;
        let read_picture = model.image.take().and_then(|image| {
            let drawing = match Shapes::of(&model, &request.install_root, &files_root, [image.width, image.height])
            {
                Shapes::None => None,
                Shapes::Read(Ok(drawing)) => Some(drawing),
                Shapes::Read(Err(note)) =>
                {
                    model.layout.notes.push(note);
                    None
                }
                Shapes::Late(late) =>
                {
                    late_shapes = Some(late);
                    None
                }
            };
            return MapPicture::build_drawn(&image, drawing);
        });
        let picture = held_picture.or(read_picture.map(Arc::new));
        let save = opened.label.with_doubt(model.progress.save_doubt);
        return Ok(Self { late_shapes, ..Self::new(save, model, picture, files_root) });
    }

    fn new(
        save: SaveLabel,
        model: WorldMapModel,
        picture: Option<Arc<MapPicture>>,
        files_root: PathBuf,
    ) -> Self
    {
        let icons = IconSource::of(&model.package.id, &files_root, model.layout.icons.as_ref());
        let mut map = Self {
            identity: next_identity(),
            save,
            model,
            icons,
            late_shapes: None,
            saved_players: None,
            picture,
            transform: None,
            districts: Arc::default(),
            land: WHOLE_PICTURE,
            closed: Arc::default(),
            turf: Arc::default(),
            unseen: Arc::default(),
            all_boundaries: Arc::default(),
            land_search: Arc::default(),
            shop_stops: Arc::default(),
            heights: Arc::default(),
            files_root,
        };
        map.fit_transform();
        return map;
    }

    /// The part of the picture a district or a region is on: where the game has its name,
    /// and all that is in it. A game may cut a district into several.
    pub(super) fn part_of_district(&self, name: &str) -> Option<egui::Rect>
    {
        let named = self.districts.iter().find(|district| return district.name == name);
        let named = named.map(|district| return egui::Rect::from_center_size(district.middle, district.size));
        let is_inside = |marker: &&MapMarker| return marker.area.as_deref() == Some(name) || marker.region.as_deref() == Some(name);
        let inside = self.model.markers.iter().filter(is_inside);
        return inside.filter_map(|marker| return self.place(marker)).fold(named, |part, place| {
            let place = egui::Rect::from_min_max(place, place);
            return Some(part.map_or(place, |part| return part.union(place)));
        });
    }

    fn fit_transform(&mut self)
    {
        self.transform = self.picture.as_ref().and_then(|picture| {
            let [width, height] = picture.size();
            return MapTransform::fit(&self.model.layout.transform, side(width), side(height)).ok();
        });
        let labels = self.model.districts().into_iter().filter_map(|district| {
            let ([x, y], [wide, high]) = (district.middle, district.sides);
            let corner = |sign: f64| return self.place_of([x + sign * wide / 2.0, y + sign * high / 2.0]);
            let (one, other) = (corner(1.0)?, corner(-1.0)?);
            let size = vec2(one.x - other.x, one.y - other.y);
            let middle = self.place_of(district.middle)?;
            // A game may have ground far out that its picture does not show.
            return WHOLE_PICTURE.contains(middle).then(|| return DistrictLabel { name: district.name, middle, size: size.abs(), is_region: district.is_region });
        });
        self.districts = Arc::new(labels.collect());
        // cast: allow a height is some hundred metres
        let heights = self.model.landmarks.heights.all().filter_map(|(world, height)| return Some((by_place(self.place_of(world)?), height as f32)));
        self.heights = Arc::new(heights.collect());
        (self.all_boundaries, self.land_search) = (Arc::default(), Arc::default());
        let districts = self.districts.iter().map(|district| return egui::Rect::from_center_size(district.middle, district.size));
        let markers = self.model.markers.iter().filter_map(|marker| return self.place(marker)).map(|place| return egui::Rect::from_min_max(place, place));
        let land = districts.chain(markers).reduce(|one, other| return one.union(other));
        self.land = land.map_or(WHOLE_PICTURE, |land| return land.intersect(WHOLE_PICTURE));
        self.lay_overlays();
    }

    /// Put what the save says about the ground onto the picture.
    fn lay_overlays(&mut self)
    {
        self.closed = Arc::new(closed_shapes(self));
        self.turf = Arc::new(turf_shapes(self));
        self.unseen = Arc::new(unseen_ground(self));
        self.shop_stops = Arc::new(venues::shop_stops(self));
        self.put_territories_on_their_ground();
    }

    /// The marker of a territory stands on ground that is drawn as its own, and the way
    /// to it leads there.
    fn put_territories_on_their_ground(&mut self)
    {
        let Some(category) = self.model.territories.as_ref().and_then(|territories| return territories.category.clone()) else
        {
            return;
        };
        let turf = Arc::clone(&self.turf);
        let moved = self.model.markers.iter().enumerate().filter(|(_, marker)| return marker.category == category);
        let moved = moved.filter_map(|(index, marker)| {
            let shape = turf.iter().find(|shape| return shape.item == marker.item_id)?;
            return Some((index, self.world_at(shape.ground_near(self.place(marker)?)?)?));
        });
        for (index, world) in moved.collect::<Vec<_>>()
        {
            if let Some(marker) = self.model.markers.get_mut(index)
            {
                marker.world = Some(world);
            }
        }
    }

    /// Whether the markers are those of this checklist. Games that share a
    /// package and a map, such as GTA IV and its episodes, list other items.
    fn marks_the_items_of(&self, progress: &ProgressLayout) -> bool
    {
        return self.model.layout.layers.iter().all(|layer| {
            let marked = self
                .model
                .markers
                .iter()
                .filter(|marker| return marker.category == layer.category)
                .map(|marker| return marker.item_id.as_str());
            let listed = progress
                .categories
                .iter()
                .filter(|category| return category.id == layer.category)
                .flat_map(|category| return category.items.iter().map(|item| return item.id.as_str()));
            return marked.eq(listed);
        });
    }

    /// The same map with the marker states of a newer save.
    fn with_checklist(&self, checklist: Checklist) -> Self
    {
        let mut model = self.model.clone();
        for marker in &mut model.markers
        {
            marker.restate(&checklist.data.progress, &checklist.report);
            marker.go_to_its_place(PlaceNumbers { steps: &checklist.report.steps, annotated: &checklist.data.annotated });
        }
        let ground = Grounded { markers: &model.markers, landmarks: &model.landmarks };
        model.players =
            player_places(&model.layout.players, &checklist.data.annotated, &checklist.data.progress, &ground);
        model.begin_near_the_players();
        model.read_overlays(&checklist.data.progress, &checklist.report, &checklist.data.annotated);
        model.unmarkable = checklist.unmarkable;
        model.beside_save = checklist.beside;
        model.progress = checklist.report;
        let mut map = Self {
            identity: next_identity(),
            save: checklist.save,
            model,
            picture: self.picture.clone(),
            transform: self.transform,
            districts: self.districts.clone(),
            land: self.land,
            closed: Arc::default(),
            turf: Arc::default(),
            unseen: Arc::default(),
            all_boundaries: Arc::clone(&self.all_boundaries),
            land_search: Arc::clone(&self.land_search),
            files_root: self.files_root.clone(),
            icons: self.icons.clone(),
            late_shapes: None,
            saved_players: None,
            shop_stops: Arc::default(),
            heights: Arc::clone(&self.heights),
        };
        map.lay_overlays();
        return map;
    }

    /// Tells this map from another one; the same map keeps it while it is not changed.
    pub(crate) fn identity(&self) -> u64
    {
        return self.identity;
    }

    /// Whether markers can be placed on the picture.
    pub(crate) fn can_place_markers(&self) -> bool
    {
        return self.transform.is_some();
    }

    /// How far a marker is from the nearest of the players who can do it.
    pub(crate) fn distance(&self, marker: &MapMarker) -> Option<f64>
    {
        return self.nearest_player(marker).map(|(_, distance)| return distance);
    }

    /// The one who is nearest to a marker of those who can do it, and how far away.
    pub(crate) fn nearest_player(&self, marker: &MapMarker) -> Option<(&PlayerPlace, f64)>
    {
        return nearest_player(&self.model.players, &marker.characters, marker.world?);
    }

    /// Who is nearest to a marker, when that is not the one the game was saved with.
    pub(crate) fn other_near(&self, marker: &MapMarker) -> Option<&str>
    {
        return self.nearest_player(marker)?.0.name_of_other();
    }

    /// The marker of an item; none where this map does not have it.
    pub(crate) fn marker(&self, key: &MarkerKey) -> Option<&MapMarker>
    {
        return self.model.markers.iter().find(|marker| return key.is(marker));
    }

    /// Where a marker lies on the picture, 0 to 1 on both axes; `None` without
    /// a position or a transform.
    pub(crate) fn place(&self, marker: &MapMarker) -> Option<egui::Pos2>
    {
        return self.place_of(marker.world?);
    }

    /// The same for any place of the world.
    pub(crate) fn place_of(&self, world: [f64; 2]) -> Option<egui::Pos2>
    {
        let [x, y] = self.transform?.world_to_pixel(world);
        let [width, height] = self.picture.as_ref()?.size();
        return Some(egui::pos2(narrow(x / side(width)), narrow(y / side(height))));
    }

    /// How high something lies that has this place on the picture, when the game's files say so.
    pub(crate) fn height_at(&self, place: egui::Pos2) -> Option<f32>
    {
        return self.heights.get(&by_place(place)).copied();
    }

    /// The world position of a picture point given as 0 to 1 on both axes.
    pub(crate) fn world_at(&self, point: egui::Pos2) -> Option<[f64; 2]>
    {
        return self.transform?.pixel_to_world(self.pixel_at(point)?).ok();
    }

    /// The full-size picture's pixel at a point given as 0 to 1 on both axes.
    pub(crate) fn pixel_at(&self, point: egui::Pos2) -> Option<[f64; 2]>
    {
        let [width, height] = self.picture.as_ref()?.size();
        return Some([f64::from(point.x) * side(width), f64::from(point.y) * side(height)]);
    }

    /// The place of a category in the checklist, which gives it its colour.
    pub(crate) fn category_index(&self, id: &str) -> usize
    {
        return self.model.progress.categories.iter().position(|category| return category.id == id).unwrap_or(0);
    }

    pub(crate) fn category_name<'a>(&'a self, id: &'a str) -> &'a str
    {
        if let Some(chain) = self.venue_by_id(id)
        {
            return chain.places.spec.listed_under.as_deref().unwrap_or(chain.name());
        }
        return self
            .model
            .progress
            .categories
            .iter()
            .find(|category| return category.id == id)
            .map_or(id, |category| return category.name.as_str());
    }

    /// Why the save does not tell this category's items apart, when it does
    /// not. Hand marks do not count there.
    pub(crate) fn count_only_reason(&self, category: &str) -> Option<&str>
    {
        let report = self.model.progress.categories.iter().find(|report| return report.id == category)?;
        return report.unknown_reason.as_deref();
    }

    /// Every category that has places on the map, without these, and the shops that have
    /// nothing of these.
    pub(crate) fn categories_but(&self, shown: &[String]) -> BTreeSet<String>
    {
        let others = self.model.layout.layers.iter().filter(|layer| return !shown.contains(&layer.category));
        let sells = |chain: &VenueKind<'_>| return shown.contains(&chain.id()) || chain.venue.goods.iter().any(|item| return shown.contains(&item.category));
        let shops = self.venues().filter(|chain| return !sells(chain)).map(VenueKind::id);
        return others.map(|layer| return layer.category.clone()).chain(shops).collect();
    }

    /// The pairs the user placed on this picture.
    pub(crate) fn placed_pairs(&self, game_root: &Path) -> Vec<CalibrationPoint>
    {
        return self
            .picture
            .as_ref()
            .map(|picture| return calibration::load(game_root, picture_size(picture)))
            .unwrap_or_default();
    }
}

fn picture_size(picture: &MapPicture) -> [u32; 2]
{
    return picture.size().map(|length| return u32::try_from(length).unwrap_or(u32::MAX));
}

/// A plain sentence for a save whose package has no map; `None` when the load
/// failed for another reason.
fn explain_missing_map(request: &SaveRequest, marks: &ManualMarks) -> Option<String>
{
    let package = Checklist::read(request, marks).ok()?.report.package?;
    if package_file(&package.id, "world-map.toml").is_some()
    {
        return None;
    }
    return Some(format!(
        "There is no map for this game: its package `{}` has none. The Completion tab still \
         lists what this save has left to do.",
        package.id
    ));
}

/// A picture side as a float; sides are far below what an `f64` holds exactly.
fn side(length: usize) -> f64
{
    return u32::try_from(length).map_or(f64::from(u32::MAX), f64::from);
}

/// What a place on the picture is looked up by.
fn by_place(place: egui::Pos2) -> [u32; 2]
{
    return [place.x.to_bits(), place.y.to_bits()];
}

fn narrow(value: f64) -> f32
{
    // cast: allow a screen fraction needs no more precision than f32
    return value as f32;
}

/// How far a place is from the card about it, at least.
const CARD_DISTANCE: f32 = 28.0;
/// A place at the edge of the free part has its mark there, and what is next stands beside
/// the player.
const ROOM_OF_MARKS: f32 = 34.0;

/// The room beside a card that a place is moved into, at least.
const ROOM_BESIDE_CARD: f32 = 90.0;

#[derive(Default)]
pub(crate) struct MapPanelState
{
    pub(crate) map: Option<Arc<ShownMap>>,
    /// The last map read, kept while a save that cannot be read hides it, so
    /// the next save finds its picture.
    last_read: Option<Arc<ShownMap>>,
    pub(crate) error: Option<String>,
    /// The last answer to something the user did on the map.
    pub(crate) notice: Option<String>,
    pub(crate) search: String,
    pub(crate) only_missing: bool,
    /// Only what is left and can be done at this point of the story.
    pub(crate) only_now: bool,
    /// List the markers from where the player saved outwards.
    pub(crate) nearest_first: bool,
    pub(crate) hidden_categories: BTreeSet<String>,
    /// The headings of the list of places that were folded or unfolded by hand.
    turned_headings: std::collections::BTreeMap<String, bool>,
    /// Only what this person gives.
    pub(crate) person: Option<String>,
    /// Only what this one of the characters can do.
    pub(crate) character: Option<String>,
    /// Only what lies in this city or county.
    pub(crate) region: Option<String>,
    /// The list is folded away, so the map has the whole width.
    pub(crate) list_folded: bool,
    pub(crate) selected: Option<MarkerKey>,
    /// A card has opened since the map was last moved out from under one.
    card_opened: bool,
    /// It was picked out of the items at its place, and its card is about it alone.
    pub(crate) is_alone: bool,
    /// What the pointer is on in the list beside the map.
    pub(crate) pointed: Option<MarkerKey>,
    /// The same in the card over the map, for the next frame.
    pub(crate) pointed_in_card: Option<MarkerKey>,
    /// What the pointer is on, on the map itself: its row in the list is lit up.
    pub(crate) under_pointer: Vec<MarkerKey>,
    /// The category that the pointer is on there.
    pub(crate) pointed_category: Option<String>,
    /// Where the map was sent, and what is seen on the way there.
    pub(crate) camera: MapCamera,
    /// The view the map opens with, in a window of this size.
    home: Option<MapCamera>,
    pub(crate) glide: Glide,
    pub(crate) listing: MapListing,
    /// What was listed before the search, which lists the markers that it finds.
    listing_before_search: Option<MapListing>,
    /// Markers that crowd each other are drawn one by one all the same.
    pub(crate) ungrouped: bool,
    /// The names of the districts are not written on the map.
    pub(crate) names_hidden: bool,
    /// Close up there is no small map of everything in the corner.
    pub(crate) small_map_hidden: bool,
    /// The marker of the link is to be seen in three dimensions.
    visit_wanted: bool,
    /// Go along with the player as soon as it is known where they are.
    pub(crate) follow_wanted: bool,
    /// The picture is drawn dimmed, not in the game's own colours.
    pub(crate) dimmed: bool,
    /// The world itself instead of the picture.
    pub(crate) satellite: SatelliteView,
    /// The world in three dimensions in the place of the map.
    pub(crate) flight: Flight,
    /// Both of them small, for the switch between them.
    pub(crate) ground_thumbnails: GroundThumbnails,
    /// The symbols of the manager stand on the markers, not the icons of the game.
    pub(crate) icons_hidden: bool,
    /// Open what is drawn on the map with the next frame.
    pub(crate) options_wanted: bool,
    /// Open the menu of those whom the player can go to with the next frame.
    pub(crate) people_wanted: bool,
    /// The card about the map on a phone was asked for, or is to be closed.
    pub(crate) phone_wanted: bool,
    /// Open this menu of the card of the selected place.
    pub(crate) card_menu_wanted: Option<CardMenu>,
    pub(crate) calibrating: bool,
    /// The user's own pins and notes.
    pub(crate) pins: PinBoard,
    /// The way through what is still missing, while the user follows one.
    pub(crate) route: Option<MapRoute>,
    /// Somebody goes along it, to show where it leads.
    pub(crate) shown_way: Option<ShownWay>,
    /// A picture of the window shows somebody on it who has passed so many stops, such as 2.5.
    pub(crate) ride_wanted: Option<f32>,
    /// A picture of the window shows one of this category as just picked up.
    pub(crate) picked_wanted: Option<String>,
    /// How routes are travelled.
    pub(crate) travel: Travel,
    /// Which stop comes after which.
    pub(crate) order: StopOrder,
    /// Routes lead to what lies in closed areas too.
    pub(crate) through_closed: bool,
    /// The closed areas are not drawn over the map.
    pub(crate) closed_hidden: bool,
    /// Nor is who holds which part of the city.
    pub(crate) turf_hidden: bool,
    /// The player of the running game.
    pub(crate) live: LiveState,
    /// Nobody looks into the running game for that.
    pub(crate) live_hidden: bool,
    /// What the player has not been to is covered, as on the game's own map.
    pub(crate) unseen_covered: bool,
    /// The boundaries of all districts are drawn, not only of those that were picked.
    pub(crate) boundaries_shown: bool,
    /// The ground of each district is shaded by how much is done there.
    pub(crate) shares_shown: bool,
    /// The map is about how large its places are, and a click on one picks it.
    pub(crate) land_shown: bool,
    /// The land of the other games, to compare with that of this map.
    pub(crate) other_lands: OtherLands,
    /// Where the map was before that, and where it was moved for it.
    land_view: LandView,
    /// The places that are picked with their land together, as a share of all land.
    land_together: (Vec<String>, f64),
    /// How visible the markers are: less while the map is about something else.
    pub(crate) marks_seen: f32,
    /// The categories the player goes for, as the checklist has them.
    pub(crate) goals: BTreeSet<String>,
    /// Bring every shown marker into view when the map is next drawn.
    pub(crate) fit_wanted: bool,
    /// Show the way to the next stop as soon as its card has a place.
    pub(super) way_wanted: bool,
    /// Bring the places of this kind that serve the selected item into view, by their
    /// place in the model's list.
    serving_wanted: Option<usize>,
    /// Bring every shop of the chain into view whose card opens.
    venues_wanted: bool,
    /// Show the boundaries of these places when the map is next drawn.
    pub(super) area_wanted: Option<(Vec<String>, Approach)>,
    /// The places that were picked, whose boundaries are shown.
    pub(crate) outlined: Vec<OutlinedArea>,
    /// Plan a route from where the player saved as soon as the map is read.
    pub(crate) route_wanted: bool,
    /// So many minutes are all there is time for.
    pub(crate) route_minutes: Option<u16>,
    /// How many seconds one thing takes the player, where the last sessions tell.
    pub(crate) pace: Option<f64>,
    /// A route waits for somebody to say on the map where it starts: the save of this game
    /// does not know where the player is.
    pub(crate) start_asked: bool,
    /// What the saves did that came since somebody last closed the card about that.
    pub(crate) changes: Option<MapChanges>,
    /// Show what changed since the save before, as soon as the two are compared.
    pub(crate) changes_wanted: bool,
    /// Bring the places where something changed into view when the map is next drawn.
    pub(crate) changes_in_view: bool,
    /// Where the card about them ends, to the right.
    pub(crate) changes_beside: Option<f32>,
    /// The whole card stands in place of the note on what was just picked up.
    pub(crate) is_news_unfolded: bool,
    /// The times of playing, while the map shows what one of them brought.
    pub(crate) session: Option<SessionView>,
    /// The profile whose save was read last, and the one before that.
    read_profile: Option<String>,
    shown_profile: Option<String>,
    /// Where that route starts, when that is not where the game goes on.
    route_start: Option<[f64; 2]>,
    /// It is to lead through the shops that have something of these categories, or of any.
    shopping_wanted: Option<Vec<String>>,
    /// The only places it leads to, when those are not all that are shown.
    route_through: Option<Vec<MarkerKey>>,
    planning: self::planning::RoutePlanning,
    /// Another window of the program lies over the map and gets the keys.
    pub(crate) is_covered: bool,
    /// The place of the world that the open context menu is about, and the
    /// marker there.
    pub(crate) menu_place: Option<[f64; 2]>,
    pub(crate) menu_marker: Option<MarkerKey>,
    pub(crate) textures: super::map_textures::MapTextures,
    /// A marker to open once the map is there: `package:category:item`.
    link: Option<String>,
    /// The categories to show alone once the map is there.
    alone_wanted: Option<Vec<String>>,
    load: PanelLoad<ShownMap>,
    sharpening: Option<Sharpening>,
    /// The next read takes the map from the game's files again.
    from_files: bool,
}

impl MapPanelState
{
    /// Take a finished read and start the next one when the save source moved on.
    pub(crate) fn follow(
        &mut self,
        context: &egui::Context,
        source: &SaveSource,
        reading: MapReading<'_>,
    )
    {
        self.pins.follow(reading.install_root);
        if let Some(result) = self.load.take_finished()
        {
            self.show(result);
        }
        self.follow_sharpening(context);
        self.satellite.follow(context, self.map.as_deref(), reading.install_root);
        self.flight.follow(context, self.map.as_deref(), reading.install_root, self.camera.center);
        if let Some(map) = self.map.as_ref().filter(|_| return self.land_shown)
        {
            ShownMap::find_land_area(map, context);
        }
        self.follow_player(context, Some(reading.install_root).filter(|_| return reading.is_running));
        let request = source.request(reading.install_root);
        let profile = request.profile().map(str::to_string);
        let marks = reading.marks.clone();
        let kept = if self.from_files { None } else { self.last_read.clone() };
        let was_running = self.load.is_running();
        self.load.start_if_behind(context, source.revision(), move || {
            return ShownMap::read(&request, &marks, kept.as_deref());
        });
        if !was_running && self.load.is_running()
        {
            self.read_profile = profile;
            if self.from_files
            {
                self.from_files = false;
                self.last_read = None;
            }
        }
        self.open_link();
        self.follow_planning(context);
    }

    /// Plan a route from this place, or from where the game goes on: now, or as
    /// soon as the save is read.
    pub(crate) fn want_route(&mut self, start: Option<[f64; 2]>)
    {
        self.shopping_wanted = None;
        (self.route_wanted, self.route_start, self.start_asked) = (true, start, false);
        self.route_through = None;
        self.plan_wanted_route(None);
    }

    /// Plan a route through these places and no others, whatever the map shows.
    pub(crate) fn want_route_through(&mut self, places: Vec<MarkerKey>)
    {
        self.shopping_wanted = None;
        (self.route_wanted, self.route_start, self.start_asked) = (true, None, false);
        self.route_through = Some(places);
        self.plan_wanted_route(None);
    }

    /// Plan the route that waits for its start from this place.
    pub(crate) fn start_route_at(&mut self, start: [f64; 2])
    {
        (self.route_wanted, self.route_start, self.start_asked) = (true, Some(start), false);
        self.plan_wanted_route(None);
    }

    /// Give up the route that waits for its start.
    pub(crate) fn drop_asked_route(&mut self)
    {
        (self.start_asked, self.route_through) = (false, None);
    }

    /// Whether a click on the map says where something is, and picks nothing.
    pub(crate) fn takes_a_place(&self) -> bool
    {
        return self.calibrating || self.start_asked;
    }

    pub(crate) fn is_loading(&self) -> bool
    {
        return self.load.is_running();
    }

    pub(crate) fn show(&mut self, result: Result<ShownMap, String>)
    {
        match result
        {
            Ok(map) =>
            {
                self.follow_route(&map);
                let is_same_profile = self.read_profile == self.shown_profile;
                self.shown_profile.clone_from(&self.read_profile);
                self.take_changes(&map, is_same_profile);
                let map = Arc::new(map);
                ShownMap::find_boundaries(&map);
                self.map = Some(map);
                self.last_read = self.map.clone();
                self.error = None;
            }
            Err(message) =>
            {
                self.map = None;
                self.error = Some(message);
            }
        }
    }

    /// See what this save has done of the route. When that was the stop whose
    /// card is open, go on to the next one.
    fn follow_route(&mut self, map: &ShownMap)
    {
        let Some(route) = &mut self.route else
        {
            return;
        };
        let before = route.next_index();
        let was_at_stop = route.next_stop().is_some_and(|stop| {
            return self.selected.as_ref().is_some_and(|selected| return stop.missing.contains(selected));
        });
        let done = route.follow_save(map, |marker| return self.pins.hiding(marker).is_some());
        if done == 0
        {
            return;
        }
        let is_finished = route.next_stop().is_none();
        if was_at_stop && route.next_index() != before
        {
            self.look_at_stop(map);
        }
        let count = format!("{done} {} of the route done.", if done == 1 { "stop" } else { "stops" });
        self.notice = Some(if is_finished { "Nothing on the route is missing any more.".to_string() } else { count });
    }

    /// Go to this item from where the game goes on. A route that is planned goes there
    /// first, and on from there.
    pub(crate) fn go_there(&mut self, map: &ShownMap, key: &MarkerKey)
    {
        let Some(marker) = map.marker(key) else
        {
            return;
        };
        match self.route.as_mut().filter(|route| return route.next_stop().is_some())
        {
            Some(route) => route.go_first_to(&map.model, marker),
            None =>
            {
                let start = map.model.players.first().map(|player| return player.world);
                let by = (self.travel, self.order);
                self.route = start.and_then(|start| return MapRoute::plan(&map.model, by, start, std::iter::once(marker)));
            }
        }
        self.look_at_stop(map);
        self.selected = Some(key.clone());
    }

    /// Whether the player is hunted where a marker is, or cannot even get there.
    pub(crate) fn is_in_closed_area(&self, map: &ShownMap, marker: &MapMarker) -> bool
    {
        return marker.world.is_some_and(|world| return is_closed_at(map, world));
    }

    /// Go on with this stop of the route. One where nothing is left to do is
    /// only shown.
    pub(crate) fn go_to_stop(&mut self, map: &ShownMap, index: usize)
    {
        let Some(route) = &mut self.route else
        {
            return;
        };
        if route.go_to(&map.model, index)
        {
            self.look_at_stop(map);
            return;
        }
        let item = route.stops().get(index).and_then(|stop| return stop.first_item()).cloned();
        if let Some(marker) = item.and_then(|item| return map.marker(&item))
        {
            self.look_at(map, marker);
        }
    }

    /// Leave a stop out of the route. The map only moves when that was the next.
    pub(crate) fn leave_out(&mut self, map: &ShownMap, index: usize)
    {
        let Some(route) = &mut self.route else
        {
            return;
        };
        let was_next = route.next_index() == index;
        route.leave_out(&map.model, index);
        if route.stops().is_empty() && route.closed_off() == 0
        {
            self.route = None;
        }
        if was_next
        {
            self.look_at_stop(map);
        }
    }

    /// Show the next stop of the route and select what is missing there.
    pub(crate) fn look_at_stop(&mut self, map: &ShownMap)
    {
        // Whoever goes along with the player stays with them: the sign with the next turn says
        // where the way leads.
        if self.live.is_followed
        {
            return;
        }
        let Some(stop) = self.route.as_ref().and_then(MapRoute::next_stop) else
        {
            return;
        };
        self.selected = stop.missing.first().cloned();
        self.pins.selected = None;
        self.card_opened = true;
        self.notice = None;
        if let Some(point) = map.place_of(stop.world)
        {
            self.camera.look_at(point, MARKER_ZOOM);
        }
        self.way_wanted = true;
    }

    /// Drop everything read for the previous game.
    pub(crate) fn close_game(&mut self)
    {
        self.load.abandon();
        self.map = None;
        self.last_read = None;
        self.sharpening = None;
        self.textures = super::map_textures::MapTextures::default();
        self.satellite.forget();
        self.flight.forget();
        self.error = None;
        self.notice = None;
        self.search.clear();
        self.hidden_categories.clear();
        self.alone_wanted = None;
        (self.person, self.region, self.character) = (None, None, None);
        self.selected = None;
        (self.route, self.shown_way) = (None, None);
        self.menu_place = None;
        self.menu_marker = None;
        self.link = None;
        (self.outlined, self.area_wanted) = (Vec::new(), None);
        (self.fit_wanted, self.serving_wanted) = (false, None);
        (self.route_wanted, self.route_start, self.route_through, self.start_asked) = (false, None, None, false);
        (self.changes, self.changes_wanted, self.changes_in_view, self.session) = (None, false, false, None);
        self.forget_view();
        self.glide.arrive();
        self.live.end();
        self.calibrating = false;
        self.from_files = true;
    }

    /// Open the next map with the view it opens with.
    pub(crate) fn forget_view(&mut self)
    {
        (self.camera, self.home) = (MapCamera::default(), None);
    }

    /// Whether nobody moved the map away from the view it opens with.
    pub(crate) fn is_home(&self) -> bool
    {
        return self.camera == self.home.unwrap_or_default();
    }

    pub(crate) fn go_home(&mut self)
    {
        self.camera = self.home.unwrap_or_default().sent();
    }

    /// Keep all the land in view while the size of the canvas changes, unless
    /// the map was moved.
    pub(crate) fn stay_home(&mut self, map: &ShownMap, canvas: egui::Rect, picture: egui::Vec2)
    {
        let home = MapCamera::beside_buttons(canvas, picture, map.land);
        if self.home == Some(home)
        {
            return;
        }
        if self.is_home()
        {
            self.glide.by_hand(&mut self.camera, |camera| *camera = home);
        }
        self.home = Some(home);
    }

    /// Read the image, the positions and the save again.
    pub(crate) fn reload_from_files(&mut self)
    {
        self.from_files = true;
        self.load.forget();
    }

    /// Read the marker states again; the map itself is kept.
    pub(crate) fn marks_changed(&mut self)
    {
        self.load.forget();
    }

    /// Whether anything keeps markers from being seen, besides those the user hid.
    pub(crate) fn is_filtered(&self) -> bool
    {
        return !self.search.is_empty()
            || self.only_missing
            || self.only_now
            || self.person.is_some()
            || self.character.is_some()
            || self.region.is_some()
            || !self.hidden_categories.is_empty();
    }

    /// A search lists the markers that it finds. Without one the list from before is back,
    /// unless another was chosen meanwhile.
    pub(crate) fn list_what_is_found(&mut self)
    {
        let is_searching = !self.search.trim().is_empty();
        match self.listing_before_search.take()
        {
            None if is_searching => self.listing_before_search = Some(std::mem::replace(&mut self.listing, MapListing::Markers)),
            Some(before) if is_searching => self.listing_before_search = Some(before),
            Some(before) if self.listing == MapListing::Markers => self.listing = before,
            _ => {}
        }
    }

    /// What the filters are looking for, as a word after a figure: `12 now`.
    /// None while they let every item through.
    pub(crate) fn wanted_word(&self) -> Option<&'static str>
    {
        return match (self.only_now, self.only_missing)
        {
            (true, _) => Some("now"),
            (false, true) => Some("left"),
            _ => (self.person.is_some() || self.character.is_some() || !self.search.trim().is_empty()).then_some("found"),
        };
    }

    pub(crate) fn clear_filters(&mut self)
    {
        self.search.clear();
        (self.only_missing, self.only_now) = (false, false);
        (self.person, self.region, self.character) = (None, None, None);
        self.hidden_categories.clear();
        self.alone_wanted = None;
    }

    /// Hide items, or show them again.
    pub(crate) fn hide(&mut self, map: &ShownMap, keys: &[MarkerKey], hiding: Option<Hiding>) -> Result<(), String>
    {
        self.pins.set_hiding(keys, hiding)?;
        // A planned route passes by what is hidden.
        self.follow_route(map);
        let is_gone = hiding == Some(Hiding::Invisible) && self.selected.as_ref().is_some_and(|key| return keys.contains(key));
        if is_gone
        {
            self.selected = None;
        }
        let name = keys.first().and_then(|key| return map.model.markers.iter().find(|marker| return key.is(marker)));
        let name = name.map_or("The item", |marker| return marker.item_name.as_str());
        let what = if keys.len() > 1 { format!("{} items are", keys.len()) } else { format!("{name} is") };
        self.notice = match hiding
        {
            Some(Hiding::Invisible) => Some(format!("{what} hidden. The list Hidden brings it back.")),
            Some(Hiding::Faded) | None => None,
        };
        return Ok(());
    }

    /// Whether the markers of a category are shown at all.
    pub(crate) fn shows_category(&self, category: &str) -> bool
    {
        return !self.hidden_categories.contains(category);
    }

    /// Whether a marker is seen: its category is shown and the filters let it through.
    pub(crate) fn shows(&self, map: &ShownMap, marker: &MapMarker) -> bool
    {
        return !self.hidden_categories.contains(&marker.category) && self.lets_through(map, marker);
    }

    /// What the list is about, in a few words.
    pub(crate) fn subject(&self, map: &ShownMap) -> String
    {
        let shown: BTreeSet<&str> = map.model.markers.iter().map(|marker| return marker.category.as_str()).filter(|category| return !self.hidden_categories.contains(*category)).collect();
        let is_narrowed = self.person.is_some() || self.character.is_some() || self.region.is_some() || !self.search.trim().is_empty();
        return match shown.first().filter(|_| return shown.len() == 1 && !is_narrowed)
        {
            Some(category) => map.category_name(category).to_string(),
            None if is_narrowed || !self.hidden_categories.is_empty() => "What the list shows".to_string(),
            None => "Everything on the map".to_string(),
        };
    }

    /// Shade the districts by how much is done there, or stop that.
    pub(crate) fn turn_shares(&mut self)
    {
        let is_shown = !self.shares_shown;
        if is_shown
        {
            // The map can be about one of the two at a time.
            self.close_session();
            self.land_shown = false;
        }
        self.shares_shown = is_shown;
    }

    /// Compare how large the places of the map are, or stop that. The map is about one
    /// thing at a time.
    pub(crate) fn turn_land(&mut self)
    {
        let is_shown = !self.land_shown;
        if is_shown
        {
            self.close_session();
            self.shares_shown = false;
            self.selected = None;
            // Where the card ends is known once it is drawn.
            self.changes_beside = None;
            self.land_view = LandView::Wanted { before: self.camera };
        }
        else if let LandView::Shown { before, moved } = std::mem::take(&mut self.land_view)
            && self.camera == moved
        {
            self.camera = before.sent();
        }
        self.outlined.clear();
        self.other_lands.laid = None;
        self.land_shown = is_shown;
    }

    /// Its places are compared beside the map and not in a card over it, so the map can be
    /// where it was. When the list is folded away the card comes back.
    pub(crate) fn land_is_beside_the_map(&mut self)
    {
        self.changes_beside = None;
        if let LandView::Shown { before, moved } = self.land_view
        {
            if self.camera == moved
            {
                self.camera = before.sent();
            }
            self.land_view = LandView::Wanted { before: self.camera };
        }
    }

    /// Bring all land into view beside the card that compares its places, once that is there.
    /// Returns whether the map was moved.
    fn view_land_if_wanted(&mut self, map: &ShownMap, canvas: egui::Rect, picture: egui::Vec2) -> bool
    {
        let LandView::Wanted { before } = self.land_view else
        {
            return false;
        };
        if self.changes_beside.is_none()
        {
            return false;
        }
        self.camera.show_part_in(self.room_beside_card(canvas), canvas, picture, map.land(), MARKER_ZOOM);
        self.land_view = LandView::Shown { before, moved: self.camera };
        return true;
    }

    /// The land of all that is picked together, as a share of all land.
    pub(crate) fn land_of_picked(&mut self, land: &LandArea) -> f64
    {
        let (of, share) = &self.land_together;
        if self.outlined.iter().map(|area| return &area.name).eq(of)
        {
            return *share;
        }
        let share = land.together(&self.outlined);
        self.land_together = (self.outlined.iter().map(|area| return area.name.clone()).collect(), share);
        return share;
    }

    /// Pick exactly these places; the map stays where it is.
    pub(crate) fn pick_places<'n>(&mut self, map: &ShownMap, names: impl Iterator<Item = &'n str>)
    {
        self.outlined = names.filter_map(|name| return map.outlined(name)).collect();
    }

    /// How many items of each category the filters let through, whether the
    /// category is shown or not.
    pub(crate) fn let_through<'m>(&self, map: &'m ShownMap) -> BTreeMap<&'m str, usize>
    {
        return self.counts_of(map, |_| return true);
    }

    /// How many of those can be done now.
    pub(crate) fn let_through_now<'m>(&self, map: &'m ShownMap) -> BTreeMap<&'m str, usize>
    {
        return self.counts_of(map, MapMarker::can_be_done_now);
    }

    fn counts_of<'m>(&self, map: &'m ShownMap, is_counted: impl Fn(&MapMarker) -> bool) -> BTreeMap<&'m str, usize>
    {
        let mut counts = BTreeMap::new();
        for marker in map.model.markers.iter().filter(|marker| return is_counted(marker) && self.lets_through(map, marker))
        {
            let count: &mut usize = counts.entry(marker.category.as_str()).or_default();
            *count = count.saturating_add(1);
        }
        return counts;
    }

    /// Whether a marker is one of those the list is about, done or not.
    pub(crate) fn counts(&self, map: &ShownMap, marker: &MapMarker) -> bool
    {
        return !self.hidden_categories.contains(&marker.category) && self.is_asked_for(map, marker);
    }

    /// Whether the filters let a marker be seen, whatever its category.
    fn lets_through(&self, map: &ShownMap, marker: &MapMarker) -> bool
    {
        let is_hidden = (self.only_missing && !marker.is_open())
            || (self.only_now && !marker.can_be_done_now())
            || self.pins.hiding(marker) == Some(Hiding::Invisible);
        return !is_hidden && self.is_asked_for(map, marker);
    }

    /// Whether it fits what was chosen in the list, however far the player is with it.
    fn is_asked_for(&self, map: &ShownMap, marker: &MapMarker) -> bool
    {
        if marker.is_left_out
            || (self.person.is_some() && self.person != marker.person)
            || self.character.as_ref().is_some_and(|character| return !marker.can_be_done_by(character))
            || self.region.as_ref().is_some_and(|region| return !marker.is_in_region(region))
        {
            return false;
        }
        // Without words every marker fits, so none of the names below has to be put together.
        if self.search.trim().is_empty()
        {
            return true;
        }
        let words = SearchWords::new(&self.search);
        return map.model.fits_search(marker, &words)
            || self.pins.note(&marker.category, &marker.item_id).is_some_and(|note| return words.are_in(note));
    }

    pub(crate) fn selected_marker<'a>(&self, map: &'a ShownMap) -> Option<&'a MapMarker>
    {
        return map.marker(self.selected.as_ref()?);
    }

    pub(crate) fn hiding_of(&self, key: &MarkerKey) -> Option<Hiding>
    {
        return self.pins.hidden().find(|(hidden, _)| return hidden == key).map(|(_, hiding)| return hiding);
    }

    /// Open the card of this item and of no other at its place.
    pub(crate) fn select_alone(&mut self, marker: &MapMarker)
    {
        self.select(marker);
        self.is_alone = true;
    }

    pub(crate) fn select(&mut self, marker: &MapMarker)
    {
        // Another one is somewhere else.
        self.flight.end_visit();
        self.selected = Some(MarkerKey::of(marker));
        self.is_alone = false;
        self.pins.selected = None;
        self.card_opened = true;
        self.notice = None;
    }

    /// Bring the places of this kind that serve the selected item into view, beside its card.
    pub(crate) fn go_to_serving(&mut self, kind: usize)
    {
        (self.serving_wanted, self.card_opened) = (Some(kind), true);
    }

    pub(crate) fn select_pin(&mut self, id: u32)
    {
        self.selected = None;
        self.pins.selected = Some(id);
        self.card_opened = true;
    }

    /// Show the way to the next stop from its start to its end. Returns whether there is
    /// a way, and room for it.
    fn show_way(&mut self, map: &ShownMap, canvas: egui::Rect, (card, floor): (egui::Rect, f32)) -> bool
    {
        let Some(route) = &self.route else
        {
            return false;
        };
        let (Some(leg), Some(stop)) = (route.next_leg(), route.next_stop()) else
        {
            return false;
        };
        let ends = [route.here(), stop.world];
        let places: Vec<[f64; 2]> = leg.line.iter().chain(&ends).copied().collect();
        return self.show_beside(map, canvas, &places, (card, floor));
    }

    /// Show the selected item with every place of a kind that serves it, such as the
    /// vehicles that it brings. A card that leaves no room for them lies on some of them.
    /// Returns whether there are any.
    fn show_serving(&mut self, map: &ShownMap, canvas: egui::Rect, kind: usize, below_card: (egui::Rect, f32)) -> bool
    {
        let (Some(useful), Some(marker)) = (map.model.landmarks.useful_places.get(kind), self.selected_marker(map)) else
        {
            return false;
        };
        let places: Vec<[f64; 2]> = useful.of(marker).chain(marker.world).collect();
        if self.show_beside(map, canvas, &places, below_card)
        {
            return true;
        }
        let (Some(part), Some(picture)) = (part_with(map, &places), map.picture_size()) else
        {
            return false;
        };
        self.camera.show_part(canvas, picture, part, WAY_ZOOM);
        return true;
    }

    /// Bring all these places of the world into view, in the largest part of the map that
    /// the card and the bar below `floor` leave, or on the whole map when they lie too far
    /// apart for that. Returns whether there is room.
    fn show_beside(&mut self, map: &ShownMap, canvas: egui::Rect, places: &[[f64; 2]], (card, floor): (egui::Rect, f32)) -> bool
    {
        let (Some(part), Some(picture)) = (part_with(map, places), map.picture_size()) else
        {
            return false;
        };
        let Some(room) = room_beside(canvas, (card, floor)) else
        {
            return false;
        };
        self.camera.show_part_in(room, canvas, picture, part, WAY_ZOOM);
        let placed = self.camera.placed(canvas, picture);
        let seen = egui::Rect::from_min_max(placed.lerp_inside(part.min.to_vec2()), placed.lerp_inside(part.max.to_vec2()));
        if !canvas.contains_rect(seen)
        {
            self.camera.show_part(canvas, picture, part, WAY_ZOOM);
        }
        return true;
    }

    /// Move the map when the card that has just opened lies on the place it is
    /// about: beside the card, or below it where there is no room at its side. On a
    /// route the whole way to the place comes into view, above the bar at `floor`.
    pub(crate) fn uncover(&mut self, map: &ShownMap, canvas: egui::Rect, (card, floor): (egui::Rect, f32))
    {
        if !std::mem::take(&mut self.card_opened)
        {
            return;
        }
        if std::mem::take(&mut self.way_wanted) && self.show_way(map, canvas, (card, floor))
        {
            return;
        }
        if let Some(kind) = self.serving_wanted.take()
            && self.show_serving(map, canvas, kind, (card, floor))
        {
            return;
        }
        let shop = self.selected_venue(map);
        if std::mem::take(&mut self.venues_wanted)
            && let Some((chain, _)) = shop
        {
            // Which of them is near says little without the player.
            let player = map.model.players.iter().find(|player| return player.is_played).map(|player| return player.world);
            let places: Vec<[f64; 2]> = chain.worlds().chain(player).collect();
            if let (Some(room), Some(part), Some(picture)) = (room_beside(canvas, (card, floor)), part_with(map, &places), map.picture_size())
            {
                self.camera.show_all_in(room.shrink2(egui::vec2(ROOM_OF_MARKS, 0.0)), canvas, picture, part, WAY_ZOOM);
                return;
            }
        }
        let shop = shop.and_then(|(chain, index)| return chain.worlds().nth(index)).and_then(|world| return map.place_of(world));
        let place = match self.pins.selected_pin()
        {
            Some(pin) => map.place_of(pin.world),
            None => self.selected_marker(map).and_then(|marker| return map.place(marker)).or(shop),
        };
        let (Some(place), Some(picture)) = (place, map.picture_size()) else
        {
            return;
        };
        let covered = card.expand(CARD_DISTANCE);
        let now = self.camera.placed(canvas, picture).lerp_inside(place.to_vec2());
        if !covered.contains(now)
        {
            return;
        }
        let [beside, below] = [covered.left() - canvas.left(), canvas.bottom() - covered.bottom()];
        let clear = if beside >= ROOM_BESIDE_CARD
        {
            egui::pos2(covered.left() - beside.min(ROOM_BESIDE_CARD * 2.0) / 2.0, now.y)
        }
        else if below > 0.0
        {
            egui::pos2(now.x, covered.bottom() + below / 2.0)
        }
        else
        {
            return;
        };
        self.camera.drag(canvas, picture, egui::vec2(clear.x - now.x, clear.y - now.y));
    }

    /// Select a marker and bring it to the middle of the map.
    pub(crate) fn look_at(&mut self, map: &ShownMap, marker: &MapMarker)
    {
        self.select(marker);
        if let Some(point) = map.place(marker)
        {
            self.camera.look_at(point, MARKER_ZOOM);
        }
    }

    /// Show in three dimensions what it looks like where this marker is.
    pub(crate) fn visit(&mut self, map: &ShownMap, marker: &MapMarker)
    {
        self.look_at(map, marker);
        if let Some(point) = map.place(marker).filter(|_| return map.has_world())
        {
            self.live.is_followed = false;
            self.flight.visit(point, map.height_at(point));
        }
    }

    /// Go to a place of the world.
    pub(crate) fn look_at_place(&mut self, map: &ShownMap, place: [f64; 2])
    {
        if let Some(point) = map.place_of(place)
        {
            self.camera.look_at(point, MARKER_ZOOM);
        }
    }

    /// Let this place stand for everything that can be begun there.
    pub(crate) fn begin_at(&mut self, place: [f64; 2])
    {
        if let Some(map) = &self.map
        {
            let mut map = ShownMap::clone(map);
            map.model.begin_at(place);
            self.map = Some(Arc::new(map));
            self.last_read = self.map.clone();
        }
    }

    /// Show where the player saved.
    pub(crate) fn look_at_player(&mut self, map: &ShownMap, player: usize)
    {
        let place = map.model.players.get(player).and_then(|player| return map.place_of(player.world));
        if let Some(point) = place
        {
            self.camera.look_at(point, MARKER_ZOOM);
        }
    }

    /// The smallest part of the picture that holds every marker that is shown.
    fn shown_part(&self, map: &ShownMap) -> Option<egui::Rect>
    {
        let places = map.model.markers.iter().filter(|marker| return self.shows(map, marker));
        let shops = self.shown_venues(map).filter_map(|world| return map.place_of(world));
        let mut places = places.filter_map(|marker| return map.place(marker)).chain(shops);
        let first = places.next()?;
        return Some(places.fold(egui::Rect::from_min_max(first, first), |mut part, place| {
            part.extend_with(place);
            return part;
        }));
    }

    /// Bring every shown marker into view when that was asked for.
    pub(crate) fn fit_if_wanted(&mut self, map: &ShownMap, canvas: egui::Rect, picture: egui::Vec2)
    {
        if self.view_changes_if_wanted(map, canvas, picture) || self.view_land_if_wanted(map, canvas, picture)
        {
            self.fit_wanted = false;
        }
        if !std::mem::take(&mut self.fit_wanted)
        {
            return;
        }
        if let Some(categories) = self.alone_wanted.take()
        {
            self.hidden_categories = map.categories_but(&categories);
            // What is only sold is looked at by its shops.
            if !map.model.layout.layers.iter().any(|layer| return categories.contains(&layer.category)) && self.venues_are_there(map)
            {
                self.listing = MapListing::Places;
            }
        }
        match self.shown_part(map)
        {
            Some(part) => self.camera.show_part(canvas, picture, part, MARKER_ZOOM),
            None => self.notice = Some("None of the shown markers has a place on the map.".to_string()),
        }
    }

    /// Go to a district or a region as soon as the map is loaded.
    pub(crate) fn go_to_district(&mut self, name: String)
    {
        self.outline_all(vec![name]);
        self.selected = None;
        self.pins.selected = None;
    }

    /// Show the boundaries that were asked for, and bring them into view.
    pub(crate) fn outline_if_wanted(&mut self, map: &ShownMap, canvas: egui::Rect, picture: egui::Vec2)
    {
        let Some((names, approach)) = self.area_wanted.take() else
        {
            return;
        };
        self.outlined = names.iter().filter_map(|name| return map.outlined(name)).collect();
        let is_missing = |name: &&String| return !self.outlined.iter().any(|area| return area.name == **name);
        self.notice = names.iter().find(is_missing).map(|name| return format!("{name} has no place on the map."));
        let Some(part) = self.outlined.iter().map(OutlinedArea::part).reduce(|one, other| return one.union(other)) else
        {
            return;
        };
        let placed = self.camera.placed(canvas, picture);
        let seen = egui::Rect::from_min_max(placed.lerp_inside(part.min.to_vec2()), placed.lerp_inside(part.max.to_vec2()));
        if approach == Approach::Go || !canvas.contains_rect(seen)
        {
            self.camera.show_part(canvas, picture, part, DISTRICT_ZOOM);
        }
    }

    /// Show one of the user's pins, and open its card.
    pub(crate) fn look_at_pin(&mut self, map: &ShownMap, id: u32)
    {
        self.select_pin(id);
        let place = self.pins.selected_pin().and_then(|pin| return map.place_of(pin.world));
        if let Some(point) = place
        {
            self.camera.look_at(point, MARKER_ZOOM);
        }
    }

    /// Show the places of these categories and nothing else as soon as the map is
    /// there: all of them, or those with something missing.
    pub(crate) fn show_alone(&mut self, categories: Vec<String>, only_missing: bool)
    {
        self.clear_filters();
        self.only_missing = only_missing;
        self.selected = None;
        self.pins.selected = None;
        self.listing = MapListing::Categories;
        self.alone_wanted = Some(categories);
        self.fit_wanted = true;
    }

    /// Open a marker as soon as the map is loaded.
    pub(crate) fn follow_link(&mut self, link: String)
    {
        self.link = Some(link);
    }

    /// The same, and show in three dimensions what it looks like there.
    pub(crate) fn follow_link_there(&mut self, link: String)
    {
        self.link = Some(link);
        self.visit_wanted = true;
    }

    fn open_link(&mut self)
    {
        let (Some(map), Some(link)) = (self.map.clone(), self.link.clone()) else
        {
            return;
        };
        let parts: Vec<&str> = link.splitn(LINK_PARTS, ':').collect();
        let marker = match parts.as_slice()
        {
            [package, category, item] => map.model.find_marker(package, category, item),
            _ => None,
        };
        if marker.is_none() && self.load.is_running()
        {
            // The save being read may be the one that has it.
            return;
        }
        self.link = None;
        let is_visited = std::mem::take(&mut self.visit_wanted);
        if let [_, category, item] = parts.as_slice()
            && let key = (MarkerKey { category: (*category).to_string(), item: (*item).to_string() })
            && let Some(world) = map.venue_of(&key).and_then(|(chain, index)| return chain.worlds().nth(index))
        {
            self.select_venue(key);
            self.look_at_place(&map, world);
            return;
        }
        // What has no place of its own may be sold somewhere.
        if marker.is_none()
            && let [_, category, item] = parts.as_slice()
            && let Some(chain) = map.venues().find(|chain| return chain.venue.has(category, item))
        {
            self.look_at_venues(&map, chain.name());
            return;
        }
        // A place that is no item: the id of its kind, and which of them it is.
        if marker.is_none()
            && let [_, category, item] = parts.as_slice()
            && self.go_to_venue(&map, MarkerKey { category: (*category).to_string(), item: (*item).to_string() })
        {
            return;
        }
        let Some(marker) = marker else
        {
            self.notice = Some("This has no known place, so the map cannot show it.".to_string());
            return;
        };
        // The filters stay when they let the marker through.
        if !self.shows(&map, marker)
        {
            let hidden = std::mem::take(&mut self.hidden_categories);
            self.clear_filters();
            self.hidden_categories = hidden;
            self.hidden_categories.remove(&marker.category);
        }
        if is_visited
        {
            self.visit(&map, marker);
        }
        else
        {
            self.look_at(&map, marker);
        }
        self.notice = marker.world.is_none().then(|| {
            return format!("{} has no position in the game's files.", marker.item_name);
        });
    }

    /// Store where the selected marker belongs on the picture. Two pairs or
    /// more replace the package's own transform.
    pub(crate) fn add_calibration_pair(&mut self, game_root: &Path, point: egui::Pos2)
    {
        let Some(map) = self.map.clone() else
        {
            self.notice = Some("Load a map before calibrating it.".to_string());
            return;
        };
        let Some(marker) = self.selected_marker(&map) else
        {
            self.notice = Some("Pick a marker in the list first, then click where it belongs.".to_string());
            return;
        };
        let (Some(world), Some(pixel), Some(picture)) = (marker.world, map.pixel_at(point), map.picture.as_ref())
        else
        {
            self.notice = Some(format!(
                "{} has no world position, so it cannot calibrate the map.",
                marker.item_name
            ));
            return;
        };
        let mut pairs = map.placed_pairs(game_root);
        calibration::place(&mut pairs, CalibrationPoint { world, pixel });
        if pairs.len() > 1 && MapTransform::from_pairs(&pairs).is_err()
        {
            self.notice = Some(format!(
                "{} cannot place the map together with the markers you placed before. Nothing was saved. \
                 Pick one that lies farther from them, both sideways and up or down.",
                marker.item_name
            ));
            return;
        }
        if let Err(err) = calibration::store(game_root, picture_size(picture), &pairs)
        {
            self.notice = Some(err.to_string());
            return;
        }
        self.notice = Some(match pairs.len()
        {
            1 => "Saved the first pair. Pick another marker far from it to place the map.".to_string(),
            count => format!("Saved pair {count}. The map now follows your {count} pairs."),
        });
        let mut model = map.model.clone();
        apply_user_calibration(&mut model.layout, &pairs);
        self.map = Some(Arc::new(ShownMap::new(
            map.save.clone(),
            model,
            map.picture.clone(),
            map.files_root.clone(),
        )));
        self.last_read = self.map.clone();
        if self.load.is_running()
        {
            // The running read keeps the map as it was before this pair.
            self.reload_from_files();
        }
    }

    /// Forget the user's pairs for the picture that is shown, and leave those of
    /// other pictures. The package's own transform is read again.
    pub(crate) fn clear_calibration(&mut self, game_root: &Path)
    {
        let Some(size) = self.map.as_ref().and_then(|map| return map.picture.as_deref()).map(picture_size) else
        {
            return;
        };
        self.notice = Some(match calibration::forget(game_root, size)
        {
            Ok(_) => "Your calibration was removed.".to_string(),
            Err(err) => err.to_string(),
        });
        self.reload_from_files();
    }
}

/// What a map read needs besides the save.
#[derive(Clone, Copy)]
pub(crate) struct MapReading<'a>
{
    pub(crate) install_root: &'a Path,
    pub(crate) marks: &'a ManualMarks,
    /// The game of this folder runs.
    pub(crate) is_running: bool,
}

/// The largest part of the map that the card and the bar below `floor` leave; none where that
/// is too small to show anything in.
fn room_beside(canvas: egui::Rect, (card, floor): (egui::Rect, f32)) -> Option<egui::Rect>
{
    let covered = card.expand(CARD_DISTANCE);
    let free = egui::Rect::from_min_max(canvas.min, egui::pos2(canvas.right(), floor)).shrink(CARD_DISTANCE);
    let (beside, below) = (free.with_max_x(covered.left()), free.with_min_y(covered.bottom()));
    let room = if beside.width() * beside.height() >= below.width() * below.height() { beside } else { below };
    return (room.width().min(room.height()) >= LEAST_ROOM_FOR_WAY).then_some(room);
}

/// The smallest part of the picture that has all these places of the world.
fn part_with(map: &ShownMap, places: &[[f64; 2]]) -> Option<egui::Rect>
{
    let places = places.iter().filter_map(|world| return map.place_of(*world));
    return places.map(|place| return egui::Rect::from_min_max(place, place)).reduce(|one, other| return one.union(other));
}

#[cfg(test)]
pub(crate) mod tests;
