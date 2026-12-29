//! The land around the save, on the Overview and under the checklist: where the
//! player saved and the things that a list beside it names, each with its name
//! where they are few. A click on one opens the map there. With a route planned it
//! shows the way to the next stop, and goes along with the player of a running game.

use eframe::egui::{self, Align2, Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, mutex::Mutex, pos2, vec2};
use std::sync::Arc;
use super::asked_leg::AskedLeg;
use super::canvas::{PLAYER_MARK, PlayerMarks, begin_tiles, paint_tiles};
use super::hover_card::marker_hint;
use super::lettering::{NameChoice, draw_district_names, note, note_size};
use super::making_room::{Asides, beside_the_player};
use super::map_outline::READING;
use super::name_motion::NameMotion;
use super::name_room::Obstacles;
use super::markers::{HOVER_GROWTH, at_opacity, draw_marker, look_of_marker};
use super::open_sea::draw_open_sea;
use super::painted_sign::{PaintedSign, at_pointer};
use super::route_line::{along_the_route, draw_way_ahead};
use super::rows_in_sight::{RowsInSight, size_of_marks, steady_part};
use super::stop_numbers::StopNumbers;
use super::turn_sign::TurnSign;
use super::way_sign::WaySign;
use super::super::cards::{card, heading};
use super::super::completion_tab::map_link;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_outline::{PageOutline, come_out_of_outline};
use super::super::state_marks::Standing;
use super::super::super::state::UiTab;
use super::super::super::theme::{self, colors};
use super::super::super::window::{Glide, ManagerWindow, MapCamera, MapLook, MapPanelState, MapRoute, MapTextures, MarkerKey, ShownMap};
use crate::capabilities::world_map::MapMarker;

const LEAST_HEIGHT: f32 = 300.0;

/// Taller than this share of its width the picture shows more sea than places.
const MOST_OF_WIDTH: f32 = 1.2;

/// What the heading and the edge of the card take from the height.
const AROUND_PICTURE: f32 = 78.0;

/// The least room for the card with the picture in it.
pub(in super::super) const LEAST_LAND: f32 = LEAST_HEIGHT + AROUND_PICTURE;

const MARK_RADIUS: f32 = 13.0;

/// More marks than this have no names beside them, and are smaller. So are those that
/// are no stops while a route is planned.
const MOST_NAMES: usize = 14;

/// A place whose row is out of sight, in a list with more than those: a dot, behind the rest.
const DOT: f32 = 3.6;
const DOT_OPACITY: f32 = 0.85;

/// The picture ends so far before the edge of the card: a mark at its very end is whole.
const EDGE_ROOM: f32 = 12.0;

/// Two marks with one name that are nearer to each other than this have it once: a race
/// stands in the list of the races and in that of the gold medals.
const SAME_SPOT: f32 = 44.0;

/// The room around the player's mark that no name covers.
const PLAYER_ROOM: f32 = 34.0;

/// Between the player's dot and a mark beside it.
const PLAYER_GAP: f32 = 3.0;

/// Above the sign with the next turn.
const TURN_MARGIN: f32 = 8.0;

/// How far a name stands from its mark.
const NAME_GAP: f32 = 7.0;

/// Around a single place there is still this much of the picture to see.
const LEAST_PART: f32 = 0.12;

/// No closer than this, where the picture has nothing more to show.
const CLOSEST: f32 = 7.0;

/// The name that the outline of the card is kept by.
const OUTLINE: &str = "the land around";

/// What the card with the land shows, and how tall it may be.
pub(in super::super) struct LandCard<'a>
{
    pub room: f32,
    /// About the save where there is none.
    pub title: Option<&'a str>,
    pub places: &'a [MarkerKey],
    /// Beside it a card names the stops of the route, and has the button that takes the
    /// route away.
    pub has_stops_beside: bool,
}

/// What a click on the card does.
enum Opened
{
    Map,
    Marker(MarkerKey),
}

/// The part of the picture that has all these points in it, 0 to 1 on both axes.
fn part_around(points: &[Pos2]) -> Option<Rect>
{
    let first = points.first()?;
    let mut part = Rect::from_min_max(*first, *first);
    for point in points
    {
        part.extend_with(*point);
    }
    let least = vec2((LEAST_PART - part.width()).max(0.0) / 2.0, (LEAST_PART - part.height()).max(0.0) / 2.0);
    return Some(part.expand2(least));
}

/// So many stops of a route are shown, and the legs that lead to them. More would
/// hide the way to the next one.
const STOPS_SHOWN: usize = 4;

/// A frame that took longer counts as this long, in seconds.
const LONGEST_STEP: f32 = 0.05;

/// What the small map showed in the frame before.
#[derive(Default)]
struct SeenLand
{
    glide: Glide,
    /// Which picture, and when it was drawn.
    picture: usize,
    pass: u64,
    /// The part of it that the rows beside it asked for.
    part: Option<Rect>,
}

fn seen_land(ui: &egui::Ui) -> Arc<Mutex<SeenLand>>
{
    return ui.data_mut(|data| return Arc::clone(data.get_temp_mut_or_default(ui.id().with("land_view"))));
}

/// The part to show where the rows of a list lead the map. While none of them has a place
/// it stays where it is.
fn part_led(ui: &egui::Ui, picture: usize, wanted: Option<Rect>) -> Option<Rect>
{
    let seen = seen_land(ui);
    let mut seen = seen.lock();
    let is_same = seen.picture == picture && seen.pass.saturating_add(1) >= ui.ctx().cumulative_pass_nr();
    let held = seen.part.filter(|_| return is_same);
    seen.part = wanted.map(|wanted| return steady_part(held, wanted)).or(held);
    return seen.part;
}

/// The view on its way to `wanted`. A map that was not there before opens where it belongs.
fn glided(ui: &egui::Ui, picture: usize, wanted: MapCamera) -> MapCamera
{
    let seen = seen_land(ui);
    let (pass, seconds) = (ui.ctx().cumulative_pass_nr(), ui.input(|input| return input.stable_dt).min(LONGEST_STEP));
    let mut seen = seen.lock();
    if seen.picture != picture || seen.pass.saturating_add(1) < pass || ui.style().animation_time <= 0.0
    {
        seen.glide.arrive();
    }
    (seen.picture, seen.pass) = (picture, pass);
    let shown = seen.glide.follow(wanted, seconds);
    if seen.glide.is_moving(wanted)
    {
        ui.ctx().request_repaint();
    }
    return shown;
}

/// What to do at the next stops of a route, the nearest first.
fn next_marks<'m>(map: &'m ShownMap, route: &MapRoute) -> Vec<&'m MapMarker>
{
    return route.way_ahead().take(STOPS_SHOWN).filter_map(|(_, stop)| return map.stop_marker(stop.first_item()?)).collect();
}

/// So many places are seen around the player in any case, and one that is this many times
/// as far away as the one before it is not: for its sake the others would lie on a heap.
const LEAST_NEAR: usize = 3;
const FAR_JUMP: f32 = 1.8;

/// The places that lie around `player` on a picture of `size`, without those far beyond
/// the others.
fn near_ones(player: Pos2, mut places: Vec<Pos2>, size: egui::Vec2) -> Vec<Pos2>
{
    let longest = size.max_elem().max(1.0);
    let far = |place: &Pos2| return vec2((place.x - player.x) * size.x, (place.y - player.y) * size.y).length() / longest;
    places.sort_by(|one, other| return far(one).total_cmp(&far(other)));
    let cut = (LEAST_NEAR..places.len()).find(|index| {
        let at = |index: usize| return places.get(index).map(far);
        // Close to the player everything is near, whatever lies between.
        let jump = at(index.saturating_sub(1)).map(|before| return before.max(LEAST_PART / 2.0) * FAR_JUMP);
        return jump.zip(at(*index)).is_some_and(|(jump, next)| return next > jump);
    });
    places.truncate(cut.unwrap_or(places.len()));
    return places;
}

/// The places on the picture that have to be seen: the player, and the whole way to the
/// next stop, or without a route the places of the list. Around the player these are the
/// ones that lie near, and the one that is pointed at. Where the rows lead the map, only
/// theirs.
fn to_be_seen(land: &Land<'_>, markers: &[&MapMarker]) -> Vec<Pos2>
{
    let Land { map, route, has_player, pointed, rows, .. } = *land;
    let player = map.model.players.iter().filter_map(|player| return map.place_of(player.world)).next().filter(|_| return has_player);
    let way = route.and_then(MapRoute::next_leg).map(|leg| return leg.line.iter().filter_map(|world| return map.place_of(*world)));
    if let Some(way) = way
    {
        return player.into_iter().chain(way).collect();
    }
    let leading = rows.filter(|rows| return rows.leads);
    let shown = markers.iter().filter(|marker| return leading.is_none_or(|rows| return rows.has(marker)));
    let places: Vec<Pos2> = shown.filter_map(|marker| return map.place(marker)).collect();
    let Some((player, size)) = player.zip(map.picture_size()) else
    {
        return places;
    };
    let asked = markers.iter().filter(|marker| return pointed.is_some_and(|key| return key.is(marker))).filter_map(|marker| return map.place(marker));
    return std::iter::once(player).chain(asked).chain(near_ones(player, places, size)).collect();
}

fn places_of(map: &ShownMap, markers: &[&MapMarker]) -> Vec<Pos2>
{
    return markers.iter().filter_map(|marker| return map.place(marker)).collect();
}

/// The room that the marks make for whom the player can be, and for each other. Each is a place on the
/// picture with its point on the screen; `fixed` are points that stay.
fn asides_of(marks: &[(Pos2, Pos2)], fixed: &[Pos2], players: &[Pos2]) -> Asides
{
    let players: Vec<(Pos2, f32)> = players.iter().map(|at| return (*at, PLAYER_MARK + PLAYER_GAP)).collect();
    let is_on_player = |point: Pos2| return players.iter().any(|(at, reach)| return at.distance(point) < reach + MARK_RADIUS);
    let (over, free): (Vec<_>, Vec<_>) = marks.iter().copied().partition(|(_, point)| return is_on_player(*point));
    let mut stay: Vec<(Pos2, f32)> = fixed.iter().map(|at| return (*at, MARK_RADIUS)).collect();
    let mut beside = Vec::new();
    for (place, point) in over
    {
        let others: Vec<(Pos2, f32)> = stay.iter().copied().chain(free.iter().map(|(_, at)| return (*at, MARK_RADIUS))).collect();
        let aside = beside_the_player((point, MARK_RADIUS), &players, &others);
        stay.push((pos2(point.x + aside.x, point.y + aside.y), MARK_RADIUS));
        beside.push((place, aside));
    }
    stay.extend(players);
    let mut asides = Asides::of(&free, MARK_RADIUS, &stay);
    for (place, aside) in beside
    {
        asides.put(place, aside);
    }
    return asides;
}

/// Where the name of a mark stands: beside it, or where nothing else is.
fn place_of_name(canvas: Rect, mark: Pos2, letters: egui::Vec2, taken: &[Rect]) -> Option<(Pos2, Align2)>
{
    let away = MARK_RADIUS + NAME_GAP;
    let beside = [
        (pos2(mark.x + away, mark.y), Align2::LEFT_CENTER),
        (pos2(mark.x - away, mark.y), Align2::RIGHT_CENTER),
        (pos2(mark.x, mark.y - away), Align2::CENTER_BOTTOM),
        (pos2(mark.x, mark.y + away), Align2::CENTER_TOP),
    ];
    // Near an edge a long name reaches to one side only. There it may not come close to
    // another mark, whose name it would seem to be.
    let slid = [
        (pos2(mark.x + MARK_RADIUS, mark.y - away), Align2::RIGHT_BOTTOM),
        (pos2(mark.x - MARK_RADIUS, mark.y - away), Align2::LEFT_BOTTOM),
        (pos2(mark.x + MARK_RADIUS, mark.y + away), Align2::RIGHT_TOP),
        (pos2(mark.x - MARK_RADIUS, mark.y + away), Align2::LEFT_TOP),
    ];
    let is_free = |(at, anchor): &(Pos2, Align2), apart: f32| {
        let area = anchor.anchor_size(*at, letters);
        let is_own = |other: &Rect| return other.center().distance(mark) < 0.5 && other.width() < away * 2.0;
        return canvas.shrink(NAME_GAP).contains_rect(area) && !taken.iter().any(|other| return !is_own(other) && other.expand(apart).intersects(area));
    };
    let place = beside.into_iter().find(|place| return is_free(place, 0.0));
    return place.or_else(|| return slid.into_iter().find(|place| return is_free(place, NAME_GAP * 2.0)));
}

impl ManagerWindow
{
    /// Whether the Overview has a map to show, or is about to.
    pub(in super::super) fn has_land_to_show(&self) -> bool
    {
        return match &self.map_panel.map
        {
            Some(map) => map.picture.is_some(),
            None => self.map_panel.is_loading(),
        };
    }

    /// The card with the land around the save and the places, as tall as its room where
    /// that is enough.
    pub(in super::super) fn land_around(&mut self, ui: &mut egui::Ui, land: LandCard<'_>)
    {
        let LandCard { room, title, places, has_stops_beside } = land;
        self.follow_map(ui.ctx());
        if !self.has_land_to_show()
        {
            return;
        }
        let map = self.map_panel.map.clone();
        let mut opened = None;
        let mut is_ended = false;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.horizontal(|ui| {
                let around = map.as_ref().filter(|map| return map.model.players.iter().any(|player| return !player.is_start));
                let around = around.map(|map| return format!("Around {}", map.from_where()));
                let title = title.unwrap_or(around.as_deref().unwrap_or("The map"));
                heading(ui, Icon::Map, hints::map::LAND_AROUND.named(title));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if labeled_button(ui, Icon::Map, "Open the map", Weight::Plain).explained(&hints::map::OPEN_MAP).clicked()
                    {
                        opened = Some(Opened::Map);
                    }
                    // Where the route is seen it can be taken away, with one button.
                    let has_button = self.map_panel.route.is_some() && !has_stops_beside;
                    is_ended = has_button && icon_button(ui, Icon::Remove, &hints::map::END_ROUTE).clicked();
                });
            });
            let width = ui.available_width();
            let height = (room - AROUND_PICTURE).min(width * MOST_OF_WIDTH).max(LEAST_HEIGHT);
            let (canvas, response) = ui.allocate_exact_size(vec2(width, height), egui::Sense::click());
            response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Open the map"));
            if !ui.is_rect_visible(canvas)
            {
                return;
            }
            let Some(map) = &map else
            {
                ui.painter().rect_filled(canvas, CornerRadius::same(theme::CONTROL_CORNER), colors(ui).sunken);
                PageOutline::begin(ui, OUTLINE).told(canvas.center(), READING);
                response.explained(hints::map::LAND_PICTURE.now("The map is still being read."));
                return;
            };
            let markers: Vec<&MapMarker> = places.iter().filter_map(|key| return map.marker(key)).filter(|marker| return map.place(marker).is_some()).collect();
            // The picture borrows the whole panel, so its tiles are out of it meanwhile.
            let mut textures = std::mem::take(&mut self.map_panel.textures);
            let panel = &self.map_panel;
            let land = Land { panel, map, pointed: panel.pointed.as_ref(), route: panel.route.as_ref(), has_player: true, rows: None };
            land.begin(ui, &mut textures);
            let pointed = land.draw(ui, &mut textures, canvas, &response, &markers);
            textures.finish();
            self.map_panel.textures = textures;
            come_out_of_outline(ui, OUTLINE, (canvas, theme::CONTROL_CORNER), colors(ui).sunken);
            let is_on_a_mark = pointed.is_some();
            if response.clicked()
            {
                opened = Some(pointed.map_or(Opened::Map, Opened::Marker));
            }
            if !is_on_a_mark
            {
                response.explained(&hints::map::LAND_PICTURE);
            }
        });
        if is_ended
        {
            self.end_route();
        }
        match opened
        {
            None => {}
            Some(Opened::Map) => self.tab = UiTab::Map,
            Some(Opened::Marker(key)) =>
            {
                if let Some(checklist) = &self.completion.checklist
                {
                    self.open_map_marker(map_link(checklist, &key.category, &key.item));
                }
            }
        }
    }
}

/// A small picture of the land, for a card with places to mark.
pub(in super::super) struct Land<'a>
{
    pub panel: &'a MapPanelState,
    pub map: &'a ShownMap,
    /// The item whose row the pointer is on.
    pub pointed: Option<&'a MarkerKey>,
    /// The way to show, instead of all the places.
    pub route: Option<&'a MapRoute>,
    /// Whether the player has to be in sight, wherever the places are.
    pub has_player: bool,
    /// The rows of a list beside it that are in sight.
    pub rows: Option<&'a RowsInSight<'a>>,
}

impl Land<'_>
{
    fn look(&self, ui: &egui::Ui) -> MapLook
    {
        return MapLook::of(self.panel.dimmed, ui.visuals().dark_mode);
    }

    /// How tall a picture with all of these places is, as a share of its width.
    pub(in super::super) fn shape(&self, markers: &[&MapMarker]) -> Option<f32>
    {
        let picture = self.map.picture_size()?;
        let part = part_around(&to_be_seen(self, markers))?;
        return Some(part.height() * picture.y / (part.width() * picture.x));
    }

    /// Before the first of the pictures that one frame draws.
    pub(in super::super) fn begin(&self, ui: &egui::Ui, textures: &mut MapTextures)
    {
        if let Some(picture) = &self.map.picture
        {
            begin_tiles(ui.ctx(), textures, picture, self.look(ui));
        }
    }

    /// Draw the picture with its marks. Returns the marker under the pointer.
    pub(in super::super) fn draw(&self, ui: &egui::Ui, textures: &mut MapTextures, canvas: Rect, response: &egui::Response, markers: &[&MapMarker]) -> Option<MarkerKey>
    {
        return draw_land(ui, self, textures, (canvas, response), markers);
    }
}

fn draw_land(ui: &egui::Ui, land: &Land<'_>, textures: &mut MapTextures, (canvas, response): (Rect, &egui::Response), markers: &[&MapMarker]) -> Option<MarkerKey>
{
    let Land { panel, map, pointed, route, rows, .. } = *land;
    let (Some(picture), Some(size)) = (&map.picture, map.picture_size()) else
    {
        return None;
    };
    let painter = ui.painter_at(canvas);
    let look = land.look(ui);
    let sign = route.and_then(|route| return WaySign::lay_out(&painter, map, route, canvas));
    let room = sign.as_ref().map_or(canvas, |sign| return sign.room_above(canvas));
    let turn = TurnSign::small(&painter, (map, route), panel.live.mark(), pos2(canvas.center().x, canvas.top() + TURN_MARGIN));
    let room = turn.as_ref().map_or(room, |turn| return Rect::from_min_max(pos2(room.left(), turn.plate.bottom()), room.max));
    let framed = canvas.shrink(EDGE_ROOM);
    let picture_id = Arc::as_ptr(picture).addr();
    let is_led = rows.is_some_and(|rows| return rows.leads);
    let part = part_around(&to_be_seen(land, markers));
    let part = if is_led { part_led(ui, picture_id, part).or_else(|| return part_around(&places_of(map, markers))) } else { part };
    let wanted = map.view_in((room.shrink(EDGE_ROOM), framed), part, CLOSEST)?;
    let placed = glided(ui, picture_id, wanted).placed(framed, size);
    draw_open_sea(&painter, picture, look, placed, colors(ui).sunken);
    paint_tiles(&painter, textures, picture, placed);

    let route = route.filter(|route| return route.next_stop().is_some());
    let next = route.map(|route| return next_marks(map, route)).unwrap_or_default();
    // What the list names is there as well, and a stop is not drawn twice.
    let others = markers.iter().copied().filter(|marker| return !next.iter().any(|stop| return MarkerKey::of(stop).is(marker)));
    let markers: Vec<&MapMarker> = next.iter().copied().chain(others).collect();
    let numbers = route.map(|route| return StopNumbers::lay_out(&painter, map, route, placed, (MARK_RADIUS, STOPS_SHOWN))).unwrap_or_default();
    let places: Vec<(&MapMarker, Pos2)> = markers.iter().filter_map(|marker| return Some((*marker, map.place(marker)?))).collect();
    let on_screen = |place: Pos2| return placed.lerp_inside(place.to_vec2());
    let players_at: Vec<Pos2> = map.model.players.iter().filter_map(|player| return map.place_of(player.world)).map(on_screen).collect();
    // The stops of a route have their numbers beside them, and stay.
    let (stops, others) = places.split_at(next.len().min(places.len()));
    let fixed: Vec<Pos2> = stops.iter().map(|(_, place)| return on_screen(*place)).collect();
    let asides = if places.len() > MOST_NAMES
    {
        Asides::default()
    }
    else
    {
        asides_of(&others.iter().map(|(_, place)| return (*place, on_screen(*place))).collect::<Vec<_>>(), &fixed, &players_at)
    };
    let asides = asides.eased(ui.ctx(), (ui.id().with("land_marks_aside"), picture_id));
    let spots: Vec<(&MapMarker, Pos2)> = places.iter().map(|(marker, place)| return (*marker, asides.aside(*place, on_screen(*place)))).collect();
    let mut taken: Vec<Rect> = spots.iter().map(|(_, at)| return Rect::from_center_size(*at, vec2(MARK_RADIUS * 2.0, MARK_RADIUS * 2.0))).collect();
    taken.extend(players_at.iter().map(|at| return Rect::from_center_size(*at, vec2(PLAYER_ROOM, PLAYER_ROOM))));
    taken.extend(numbers.covered().chain(sign.iter().map(|sign| return sign.area)).chain(turn.iter().map(|turn| return turn.plate)));
    // With a route the stops are what matters, and all else steps back.
    let named = if route.is_some() { next.len() } else if spots.len() <= MOST_NAMES { spots.len() } else { 0 };
    let way = route.map(|route| return along_the_route(canvas, map, route, placed, STOPS_SHOWN)).unwrap_or_default();
    let mut names: Vec<(&str, Pos2, Align2)> = Vec::new();
    for (index, (marker, at)) in spots.iter().enumerate().take(named)
    {
        let is_same = |(other, there): &(&MapMarker, Pos2)| return other.item_name == marker.item_name && there.distance(*at) < SAME_SPOT;
        if spots.iter().take(index).any(is_same)
        {
            continue;
        }
        let letters = note_size(&painter, &marker.item_name);
        let beside_the_way: Vec<Rect> = taken.iter().chain(&way).copied().collect();
        let free = place_of_name(canvas, *at, letters, &beside_the_way).or_else(|| return place_of_name(canvas, *at, letters, &taken));
        if let Some((corner, anchor)) = free
        {
            taken.push(anchor.anchor_size(corner, letters));
            names.push((&marker.item_name, corner, anchor));
        }
    }
    let players = PlayerMarks::lay_out(&painter, (map, panel.live.mark()), placed, (&taken, &[], &[]));
    taken.extend(players.covered());
    let obstacles = Obstacles { plates: taken, faint: way, ..Obstacles::default() };
    if let Some(route) = route
    {
        draw_way_ahead(&painter, map, route, placed, (STOPS_SHOWN, AskedLeg::default()));
    }
    let motion = NameMotion::follow(ui.ctx(), ui.id().with("land_names"), picture_id);
    draw_district_names(&painter, &map.districts, placed, &obstacles, look, (NameChoice::default(), motion));

    let pointer = response.hover_pos();
    let is_sign_pointed = pointer.is_some_and(|pointer| return sign.as_ref().is_some_and(|sign| return sign.area.contains(pointer)));
    let under = pointer.filter(|_| return !is_sign_pointed).and_then(|pointer| {
        let near = spots.iter().map(|(marker, at)| return (at.distance(pointer), *marker)).filter(|(distance, _)| return *distance <= MARK_RADIUS + 4.0);
        return near.min_by(|(one, _), (other, _)| return one.total_cmp(other)).map(|(_, marker)| return marker);
    });
    let saved = players.draw(&painter, false, pointer);
    // Of a short list every place has its whole mark.
    let is_whole = |marker: &MapMarker| return spots.len() <= MOST_NAMES || rows.is_none_or(|rows| return rows.has(marker));
    let (dots, whole): (Vec<_>, Vec<_>) = spots.iter().enumerate().partition(|(_, (marker, _))| return !is_whole(marker));
    let small = size_of_marks(canvas.area(), whole.len());
    // The nearest one is drawn last, over the others.
    for (index, (marker, at)) in dots.into_iter().rev().chain(whole.into_iter().rev())
    {
        let key = MarkerKey::of(marker);
        let is_pointed = under.is_some_and(|under| return key.is(under)) || pointed.is_some_and(|pointed| return pointed.is(marker));
        let animated = |what: &str, is_so: bool| return ui.ctx().animate_bool(ui.id().with((what, &marker.category, &marker.item_id)), is_so);
        let near = animated("near", is_pointed);
        // A dot grows into its mark when its row comes into sight.
        let grown = animated("whole", is_whole(marker)).max(near);
        let radius = egui::lerp(DOT..=if index < named { MARK_RADIUS } else { small }, grown) + HOVER_GROWTH * near;
        let painter = at_opacity(&painter, egui::lerp(DOT_OPACITY..=1.0, grown));
        painter.circle_filled(pos2(at.x, at.y + 1.5), radius + 2.0, Color32::from_black_alpha(110).gamma_multiply(grown));
        // A ring around a dot would be more than the dot.
        if grown < 0.5
        {
            look_of_marker(map, marker).paint_marker(&painter, *at, radius, Standing::of(marker));
            continue;
        }
        draw_marker(&painter, map, marker, *at, radius);
        if near > 0.0
        {
            painter.circle_stroke(*at, radius + 4.0, Stroke::new(2.5_f32, Color32::WHITE.gamma_multiply(near)));
        }
    }
    // Who plays right now sees where they are, whatever lies there.
    let told = players.draw(&painter, true, pointer).or(saved);
    numbers.draw(&painter);
    players.draw_names(&painter);
    for (name, corner, anchor) in names
    {
        note(&painter, corner, anchor, name);
    }
    if let Some((at, text)) = told
    {
        note(&painter, pos2(at.x, at.y - PLAYER_ROOM / 2.0), Align2::CENTER_BOTTOM, &text);
    }
    let sign_area = sign.as_ref().map(|sign| return sign.area);
    if let Some(sign) = sign
    {
        sign.draw(&painter, is_sign_pointed);
    }
    if let Some(turn) = turn
    {
        turn.draw(&painter);
    }
    round_the_corners(ui, canvas);

    let response = response.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
    if let Some(marker) = under
    {
        let words = panel.pins.note(&marker.category, &marker.item_id);
        at_pointer(&response, (&marker.category, &marker.item_id)).explained_by(|ui| marker_hint(ui, map, marker, words));
    }
    let next = next.first().copied().filter(|_| return is_sign_pointed);
    if let Some(area) = sign_area.filter(|_| return next.is_some())
    {
        PaintedSign::new(area, &hints::map::WAY_SIGN).explain(&response);
    }
    return under.or(next).map(MarkerKey::of);
}

/// The tiles of a picture end square; the card around it covers their corners.
fn round_the_corners(ui: &egui::Ui, canvas: Rect)
{
    let corner = CornerRadius::same(theme::CONTROL_CORNER);
    let colors = colors(ui);
    ui.painter().rect_stroke(canvas, corner, Stroke::new(5.0_f32, colors.surface), StrokeKind::Outside);
    ui.painter().rect_stroke(canvas, corner, Stroke::new(1.0_f32, colors.line), StrokeKind::Inside);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::collections::HashSet;
    use super::super::super::super::window::sample_map;

    const CANVAS: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(600.0, 300.0) };
    const LETTERS: egui::Vec2 = vec2(90.0, 26.0);

    #[test]
    fn the_land_shown_has_every_place_and_some_ground_around_a_single_one()
    {
        let part = part_around(&[pos2(0.2, 0.3), pos2(0.6, 0.8)]).expect("two places");
        assert_eq!((part.min, part.max), (pos2(0.2, 0.3), pos2(0.6, 0.8)));
        let single = part_around(&[pos2(0.5, 0.5)]).expect("one place");
        assert!((single.width() - LEAST_PART).abs() < 1.0e-6 && single.center().distance(pos2(0.5, 0.5)) < 1.0e-6);
        assert_eq!(part_around(&[]), None);
    }

    #[test]
    fn a_place_far_beyond_the_others_does_not_heap_them_up()
    {
        let (player, size) = (pos2(0.5, 0.5), vec2(1000.0, 1000.0));
        let around = |far: &[f32]| -> usize {
            // One after the other to the right and to the left.
            let places = far.iter().enumerate().map(|(index, far)| return pos2(if index % 2 == 0 { 0.5 + far } else { 0.5 - far }, 0.5));
            return near_ones(player, places.collect(), size).len();
        };
        assert_eq!(around(&[0.36, 0.02, 0.10, 0.12, 0.35]), 3, "the two far ones are left to the map");
        assert_eq!(around(&[0.02, 0.10, 0.15, 0.22, 0.35]), 5, "each is only a little further than the one before");
        assert_eq!(around(&[0.02, 0.30, 0.35]), 3, "of three every one is shown");
        assert_eq!(around(&[0.001, 0.002, 0.01, 0.05]), 4, "all of them are near");
        assert_eq!(around(&[]), 0);
    }

    #[test]
    fn with_a_route_the_way_to_the_next_stop_is_shown_and_not_the_whole_list()
    {
        let map = sample_map();
        let mut panel = MapPanelState::default();
        let all: Vec<&MapMarker> = map.model.markers.iter().collect();
        let place = |name: &str| return all.iter().find(|marker| return marker.item_name == name).and_then(|marker| return map.place(marker));
        let (hilltop, bridge) = (place("Hilltop").expect("it is on the map"), place("Bridge").expect("it is on the map"));
        let without = to_be_seen(&Land { panel: &panel, map: &map, pointed: None, route: None, has_player: true, rows: None }, &all);
        assert!(without.contains(&hilltop) && without.contains(&bridge));
        panel.plan_route(&map, [0.0, 0.0]);
        let way = to_be_seen(&Land { panel: &panel, map: &map, pointed: None, route: panel.route.as_ref(), has_player: true, rows: None }, &all);
        assert!(way.contains(&hilltop) && !way.contains(&bridge), "{way:?}");
        let names: Vec<&str> = next_marks(&map, panel.route.as_ref().expect("it is planned")).iter().map(|marker| return marker.item_name.as_str()).collect();
        assert_eq!(names, ["Hilltop"]);
    }

    #[test]
    fn a_list_by_distance_shows_where_its_rows_in_sight_are()
    {
        let map = sample_map();
        let panel = MapPanelState::default();
        let all: Vec<&MapMarker> = map.model.markers.iter().collect();
        let first = all.iter().find(|marker| return marker.item_name == "Hilltop").expect("it is on the map");
        let items = HashSet::from([(first.category.as_str(), first.item_id.as_str())]);
        let seen = |leads: bool| {
            let rows = RowsInSight { items: items.clone(), leads };
            return to_be_seen(&Land { panel: &panel, map: &map, pointed: None, route: None, has_player: false, rows: Some(&rows) }, &all);
        };
        assert_eq!(seen(true), [map.place(first).expect("it has a place")]);
        assert_eq!(seen(false), places_of(&map, &all), "any other list shows all it has");
    }

    /// Where the middle of the canvas looks after so many frames with this view wanted.
    fn view_after(context: &egui::Context, frames: usize, wanted: MapCamera) -> Pos2
    {
        let mut shown = None;
        for _ in 0..frames
        {
            let _ = context.run(egui::RawInput::default(), |context| {
                egui::CentralPanel::default().show(context, |ui| shown = Some(glided(ui, 1, wanted).center));
            });
        }
        return shown.expect("a frame was drawn");
    }

    #[test]
    fn the_view_glides_with_the_player_and_opens_in_its_place()
    {
        let context = egui::Context::default();
        let at = |x: f32| {
            let mut camera = MapCamera::default();
            camera.look_at(pos2(x, 0.5), 4.0);
            return camera;
        };
        assert_eq!(view_after(&context, 1, at(0.4)), pos2(0.4, 0.5), "it opens there");
        let on_its_way = view_after(&context, 1, at(0.6));
        assert!(on_its_way.x > 0.4 && on_its_way.x < 0.6, "{on_its_way:?}");
        assert_eq!(view_after(&context, 200, at(0.6)), pos2(0.6, 0.5));
        // Other pages were looked at meanwhile.
        for _ in 0..3
        {
            let _ = context.run(egui::RawInput::default(), |_| {});
        }
        assert_eq!(view_after(&context, 1, at(0.3)), pos2(0.3, 0.5));
    }

    #[test]
    fn marks_leave_the_player_in_sight_and_the_stops_where_they_are()
    {
        let (player, stop) = (pos2(200.0, 150.0), pos2(228.0, 150.0));
        let marks = [(pos2(0.1, 0.1), pos2(203.0, 148.0)), (pos2(0.2, 0.2), pos2(196.0, 155.0)), (pos2(0.9, 0.9), pos2(500.0, 90.0))];
        let asides = asides_of(&marks, &[stop], &[player, pos2(500.0, 200.0)]);
        let stand: Vec<Pos2> = marks.iter().map(|(place, point)| return asides.aside(*place, *point)).collect();
        for (index, at) in stand.iter().enumerate()
        {
            assert!(at.distance(player) >= PLAYER_MARK + MARK_RADIUS, "{at:?} lies over the player");
            assert!(at.distance(stop) > MARK_RADIUS * 1.5, "{at:?} lies over the stop");
            assert!(stand.iter().skip(index.saturating_add(1)).all(|other| return other.distance(*at) > MARK_RADIUS * 1.5), "{stand:?}");
        }
        assert_eq!(stand.last(), Some(&pos2(500.0, 90.0)), "what is alone stays on its place");
    }

    #[test]
    fn a_name_goes_to_the_side_that_is_free_and_on_the_picture()
    {
        let side = |mark: Pos2, taken: &[Rect]| return place_of_name(CANVAS, mark, LETTERS, taken).map(|(_, anchor)| return anchor);
        assert_eq!(side(pos2(300.0, 150.0), &[]), Some(Align2::LEFT_CENTER));
        assert_eq!(side(pos2(560.0, 150.0), &[]), Some(Align2::RIGHT_CENTER), "it would be cut off on the right");
        let on_both_sides = [Rect::from_min_max(pos2(320.0, 140.0), pos2(400.0, 160.0)), Rect::from_min_max(pos2(200.0, 140.0), pos2(280.0, 160.0))];
        assert_eq!(side(pos2(300.0, 150.0), &on_both_sides), Some(Align2::CENTER_BOTTOM));
        let above_too = [on_both_sides.as_slice(), &[Rect::from_min_max(pos2(200.0, 90.0), pos2(400.0, 130.0))]].concat();
        assert_eq!(side(pos2(300.0, 150.0), &above_too), Some(Align2::CENTER_TOP));
        assert_eq!(side(pos2(580.0, 260.0), &[Rect::from_min_max(pos2(470.0, 258.0), pos2(560.0, 288.0))]), Some(Align2::RIGHT_BOTTOM), "it reaches to the other side");
        assert_eq!(side(pos2(300.0, 150.0), &[CANVAS]), None, "no name rather than one over another");
    }
}
