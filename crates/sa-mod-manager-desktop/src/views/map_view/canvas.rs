//! The map itself: drag to move, wheel to zoom about the pointer, and markers
//! that show their name under the pointer and are selected with a click.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Vec2, pos2, vec2};
use super::asked_leg::{AskedLeg, leg_to, stop_line};
use super::MapAction;
use super::next_tag::NextTag;
use super::area_boundary::{BoundaryChoice, boundary_note, draw_boundaries};
use super::category_spotlight::opacity_behind;
use super::changed_places::{ChangedPlaces, changed_line};
use super::district_shares::{DistrictShares, SharesLegend, shaded_ground};
use super::closed_areas::{barrier_marks, closed_labels, closed_sign_at, draw_barriers, draw_closed_areas, draw_closed_labels};
use super::floating_windows::WindowsOverMap;
use super::found_places::follow_search;
use super::further_places::{FurtherPlace, FurtherPlaces, further_text};
use super::ground_overlays::{draw_turf, draw_unseen, draw_turf_legend, is_turf_in_view, turf_legend};
use super::card_beside::MapOnScreen;
use super::hover_card::{bubble_hint, hint_at_mark, item_hint, marker_hint, named_place_hint};
use super::item_ring::{Held, ItemRing, Pointing};
use super::keys::map_keys;
use super::laid_land::{draw_laid_land, laid_in_words};
use super::landings::Landings;
use super::lettering::{NameChoice, draw_district_names, note, note_plate, note_within};
use super::markers::{Hit, Marks, at_opacity};
use super::no_map::no_picture_card;
use super::open_sea::draw_open_sea;
use super::own_pins::{draw_pins, marker_menu, pin_at, pin_text, place_menu};
use super::painted_sign::{PaintedSign, at_pointer, said_in_lines};
use super::person_names::PersonNames;
use super::pointed::draw_pointed;
use super::name_motion::NameMotion;
use super::name_room::Obstacles;
use super::route_line::{along_the_route, draw_route, is_in_sight};
use super::stop_numbers::{StopNumbers, draw_ends};
use super::small_map::SmallMap;
use super::turn_sign::TurnSign;
use super::useful_spots::{UsefulSpot, UsefulSpots, useful_text};
use super::venue_card::venue_hint;
use super::venue_marks::VenueMarks;
use super::ground_switch::{ground_switch, satellite_status};
use super::view_controls::{ControlPlates, OVERLAY_MARGIN, ZOOM_STEP, corner_buttons, fold_button, subject_buttons};
use super::super::hint::{Explained, Hint, Said};
use super::super::hints;
use super::super::super::theme::colors;
use super::super::super::window::{SatelliteView, MapCamera, MapLook, MapPanelState, MapPicture, MapTextures, MarkerKey, ShownMap, TILE_SIDE, TileBatch, TileInstance};
use std::sync::Arc;

mod place_note;
mod players;
pub(super) use self::place_note::place_note;
use self::players::dots_of_players;
pub(super) use self::players::{PLAYER_COLOR, PLAYER_MARK, PlayerMarks, player_text};

/// Zoom per point the wheel scrolls.
const WHEEL_ZOOM: f32 = 0.0025;

/// A frame that took longer moves the map no farther than this one.
const LONGEST_STEP: f32 = 0.05;

/// What is under the pointer.
#[derive(Clone)]
pub(super) enum Under
{
    Pin(u32, String),
    Mark(Hit),
    /// Something of the ring that is open around a mark.
    Ring(Held),
    /// Another place where the same can be begun.
    Further(FurtherPlace),
    /// A place that serves the selected item, such as a house to rob.
    Useful(UsefulSpot),
    /// A place that many items share, such as a shop, by its number among those drawn.
    Venue(usize),
    /// The name of a city or a district.
    Name(String),
    /// The ground of one, which a click adds to those that are picked.
    Ground(String),
    /// The same where the shade of the ground stands for what lies on it: a click goes
    /// there.
    Shaded(String),
}

pub(super) fn map_canvas(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let canvas = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(canvas, egui::Sense::click_and_drag());
    let painter = ui.painter_at(canvas);
    let (Some(picture), Some(picture_size)) = (map.picture.clone(), map.picture_size()) else
    {
        painter.rect_filled(canvas, 0.0, colors(ui).sunken);
        no_picture_card(ui, canvas, map);
        return None;
    };
    let look = MapLook::of(panel.dimmed, ui.visuals().dark_mode);
    let ground = panel.satellite.over(&picture);
    panel.camera.closest_pixel = ground.closest_pixel();
    panel.stay_home(map, canvas, picture_size);
    let mut action = if panel.is_covered { None } else { map_keys(ui, panel, canvas, picture_size) };
    move_camera(ui, panel, &response, canvas, picture_size);
    panel.fit_if_wanted(map, canvas, picture_size);
    panel.outline_if_wanted(map, canvas, picture_size);
    let shown = glided_camera(ui, panel);
    let placed = shown.placed(canvas, picture_size);
    if let Some(units) = units_of_a_point(map, placed)
    {
        panel.live.see_no_less_than(units);
    }
    follow_search(ui.ctx(), panel, map, (canvas, placed));
    draw_open_sea(&painter, &ground, look, placed, colors(ui).sunken);
    draw_tiles(&painter, panel, &ground, look, placed);
    let visible_tiles = panel.textures.visible_tiles();
    let marks = Marks::cached(ui.ctx(), panel, map, placed, shown.zoom).moving(ui.ctx(), map);
    let shares = DistrictShares::follow(ui.ctx(), panel, map, (placed, canvas));
    panel.marks_seen = opacity_behind(ui.ctx(), panel.is_about_session() || panel.land_shown).min(shares.marks_seen());
    // One colour on the ground at a time, or none of them can be read.
    let [is_turf_shown, are_closed_shown] = [panel.turf_hidden, panel.closed_hidden].map(|is_hidden| return !is_hidden && !panel.shares_shown && !panel.land_shown);
    if panel.unseen_covered && !panel.shares_shown
    {
        draw_unseen(&painter, &map.unseen, placed);
    }
    if is_turf_shown
    {
        draw_turf(&painter, &map.turf, placed);
    }
    if are_closed_shown
    {
        draw_closed_areas(&painter, &map.closed, placed);
    }
    let controls = ControlPlates::on(canvas, map);
    let windows = WindowsOverMap::of(ui.ctx(), panel, map);
    let small = SmallMap::of(ui, panel, map, (canvas, placed), &windows);
    // Away from the gangs' ground their numbers would only cover the map.
    let turf = map.model.territories.as_ref().filter(|_| return is_turf_shown);
    let turf_presence = ui.ctx().animate_bool(ui.id().with("turf_legend"), turf.is_some() && is_turf_in_view(&map.turf, placed, canvas));
    let floor = windows.floor(canvas);
    let legend = turf.filter(|_| return turf_presence > 0.0).zip(floor);
    let seen_at = |height: egui::Rangef| return SmallMap::seen_beside(small.as_ref(), windows.seen_beside_card(canvas, height), height);
    let legend = legend.and_then(|(turf, floor)| return turf_legend(ui, &painter, turf, floor, seen_at));
    let shares_legend = floor.filter(|_| return shares.is_shown()).and_then(|floor| return SharesLegend::of(ui, &painter, (&shares, panel.subject(map)), floor, seen_at));
    let top_note = TopNote::of(panel, map, (canvas, controls.beside_upper_left()), &windows);
    let turn_sign = (panel.route.is_some() && panel.live.mark().is_some()).then(|| {
        let in_its_place: Vec<Rect> = controls.all().chain(windows.all()).chain(top_note.iter().map(|note| return note.plate(&painter))).collect();
        return TurnSign::of(&painter, (map, panel.route.as_ref()), panel.live.mark(), pos2(canvas.center().x, canvas.top() + OVERLAY_MARGIN), &in_its_place);
    }).flatten();
    // Names need not go around marks that nobody sees.
    let covered = if shares.is_instead_of_marks() { Vec::new() } else { marks.covered(canvas) };
    let mut obstacles = Obstacles { marks: covered.clone(), plates: controls.all().collect(), faint: marks.below_names(canvas).collect() };
    let mut numbers = StopNumbers::default();
    let mut way: Vec<Rect> = Vec::new();
    if let Some(route) = &panel.route
    {
        numbers = StopNumbers::lay_out(&painter, map, route, placed, (marks.radius(), usize::MAX));
        way = along_the_route(canvas, map, route, placed, usize::MAX);
        obstacles.marks.extend(numbers.covered());
        obstacles.faint.extend(way.iter().copied());
    }
    obstacles.plates.extend(marks.chosen().map(|(point, reach)| return Rect::from_center_size(point, Vec2::splat(reach * 2.0))));
    let further = FurtherPlaces::lay_out(panel, map, placed, shown.zoom, marks.radius());
    let landings = Landings::lay_out(canvas, panel, map, |place| return Some(marks.point_of(place)), marks.radius());
    let useful = UsefulSpots::lay_out(canvas, panel, map, placed, marks.radius());
    let changed = ChangedPlaces::lay_out(canvas, panel, map, placed, marks.radius());
    let mut venues = VenueMarks::lay_out(canvas, panel, map, (placed, shown.zoom), marks.radius());
    let mut in_the_way = covered;
    in_the_way.extend(dots_of_players((map, panel.live.mark()), placed));
    venues.step_aside(&in_the_way);
    if !shares.is_instead_of_marks()
    {
        obstacles.marks.extend(venues.covered());
        obstacles.marks.extend(further.covered().chain(landings.covered()).chain(useful.covered()));
        obstacles.faint.extend(landings.ways());
    }
    obstacles.marks.extend(changed.covered());
    let above: Vec<Rect> = controls.all().into_iter().chain(windows.all()).chain(small.iter().map(SmallMap::plate)).collect();
    let mut figures: Vec<Rect> = numbers.covered().collect();
    figures.extend(marks.figures().filter(|_| return !shares.is_instead_of_marks()));
    let players = PlayerMarks::lay_out(&painter, (map, panel.live.mark()), placed, (&obstacles.marks, &figures, &above));
    obstacles.plates.extend(players.covered());
    obstacles.plates.extend(top_note.iter().map(|note| return note.plate(&painter)));
    obstacles.plates.extend(turn_sign.iter().map(|sign| return sign.plate));
    obstacles.plates.extend(windows.all().chain(small.iter().map(SmallMap::plate)));
    let legend_plate = shares_legend.as_ref().map(|legend| return legend.plate).or(legend.as_ref().map(|legend| return legend.plate));
    obstacles.plates.extend(legend_plate);
    let next = if shares.is_instead_of_marks() { None } else { NextTag::lay_out(&painter, &marks, map, &obstacles) };
    obstacles.plates.extend(next.iter().map(NextTag::plate));
    // Who gives a mission is named first: the name of a district finds room beside it.
    let people = PersonNames::lay_out(&painter, &marks, map, &obstacles);
    if !shares.is_instead_of_marks()
    {
        obstacles.marks.extend(people.covered());
    }
    // Before the names of shops, which give way to it.
    let closed_words = if are_closed_shown { closed_labels(&painter, &map.closed, placed, &obstacles) } else { Vec::new() };
    obstacles.plates.extend(closed_words.iter().map(|label| return label.plate));
    if !shares.is_instead_of_marks()
    {
        venues.name_them(&painter, &obstacles);
        obstacles.marks.extend(venues.covered());
    }
    if are_closed_shown
    {
        obstacles.marks.extend(barrier_marks(&map.closed, placed));
    }
    // The map can be dragged from its buttons, but the pointer on one of them is not on the ground.
    let pointer = response.hover_pos().filter(|pointer| return !controls.all().any(|plate| return plate.contains(*pointer)));
    // With Ctrl held the pointer picks ground, whatever lies on it.
    let held_keys = ui.input(|input| return input.modifiers);
    let is_picking = (held_keys.command || panel.land_shown) && !panel.takes_a_place() && !response.dragged();
    let ground = pointer.and_then(|pointer| return ground_at(map, picture_point(placed, pointer), held_keys.shift != panel.land_shown));
    let is_shown = panel.boundaries_shown;
    let pointed_ground = ground.as_deref().filter(|_| return is_picking || is_shown);
    let shaded = pointer.filter(|_| return shares.is_instead_of_marks() && !is_picking && !panel.takes_a_place());
    let shaded = shaded.and_then(|pointer| return shaded_ground(map, &shares, picture_point(placed, pointer)));
    shares.draw(&painter, map, placed, shaded);
    draw_boundaries(&painter, map, &panel.outlined, (placed, look), BoundaryChoice { is_all: is_shown, pointed: pointed_ground, is_untinted: panel.shares_shown });
    let under = pointer.filter(|_| return !is_picking).and_then(|pointer| {
        return match pin_at(map, &panel.pins, placed, pointer)
        {
            Some(pin) => Some(Under::Pin(pin.id, pin_text(pin))),
            None if shares.is_instead_of_marks() => None,
            None =>
            {
                let named = next.as_ref().and_then(|next| return next.at(pointer, &marks));
                let mark = named.or_else(|| return marks.at(pointer)).map(Under::Mark).or_else(|| return further.at(pointer).map(Under::Further));
                let useful_spot = useful.at(pointer).map(Under::Useful);
                let venue = venues.at(pointer);
                let (asked, other) = if venue.is_some_and(|venue| return venues.is_first(venue)) { (venue, None) } else { (None, venue) };
                let found = if useful.are_few() { useful_spot.or(mark) } else { mark.or(useful_spot) };
                asked.map(Under::Venue).or(found).or(other.map(Under::Venue))
            }
        };
    });
    let on = if let Some(Under::Mark(hit)) = &under { Some(*hit) } else { None };
    let is_busy = is_picking || panel.takes_a_place() || response.dragged();
    let (ring, is_ring_coming) = ItemRing::follow(&painter, &marks, map, &Pointing { at: pointer, on, is_busy });
    let held = ring.as_ref().zip(pointer).and_then(|(ring, pointer)| return ring.held(pointer));
    let under = held.map(Under::Ring).or(under);
    let hovered = if held.is_some() { None } else { on };
    let asked_leg = follow_pointer(ui, panel, map, (canvas, placed), items_under(&marks, held, hovered));
    // Below the marks and names of this map: they say where the other land lies.
    draw_laid_land(&painter, panel, map, (canvas, placed));
    let picked: Vec<&str> = panel.outlined.iter().map(|area| return area.name.as_str()).collect();
    let choice = NameChoice {
        outlined: &picked,
        pointer: pointer.filter(|_| return under.is_none() && !panel.takes_a_place()),
        only_outlined: panel.names_hidden,
        figures: Some(&shares.figures),
    };
    let spotlight = marks.draw_done(&painter, panel, map, hovered);
    if are_closed_shown
    {
        draw_barriers(&painter, &map.closed, placed);
    }
    if let Some(route) = &panel.route
    {
        draw_route(&painter, map, route, placed, asked_leg);
    }
    let asked = if let Some(Hit::Marker(index)) = hovered { Some(index) } else { None };
    let behind = at_opacity(&painter, panel.marks_seen);
    landings.draw(if asked.is_some() { &painter } else { &behind }, map, asked);
    // Names lie over the ways: they can be read there, and the way is found again beside them.
    let motion = NameMotion::follow(ui.ctx(), ui.id().with("district_names"), Arc::as_ptr(&picture).addr());
    let name = draw_district_names(&painter, &map.districts, placed, &obstacles, look, (choice, motion));
    let under = under.or_else(|| return name.map(|(name, _)| return Under::Name(name.to_string())));
    let under = match under
    {
        Some(Under::Name(name)) if is_picking => Some(Under::Ground(name)),
        None if is_picking => ground.map(Under::Ground),
        None => shaded.map(|name| return Under::Shaded(name.to_string())),
        under => under,
    };
    let is_told = !is_ring_coming || !matches!(under, Some(Under::Mark(_)));
    let sign = pointer.filter(|_| return is_told && !is_busy).and_then(|pointer| {
        // The legends lie over all else, and what is next is named beside its mark.
        let of_gangs = legend.as_ref().zip(turf).and_then(|(legend, turf)| return legend.sign_at(turf, pointer));
        let of_shades = || return PaintedSign::among(shares_legend.iter().map(|legend| return legend.plate), pointer, &hints::map::SHARES_SCALE);
        let of_turn = || return turn_sign.as_ref().and_then(|sign| return sign.sign_at(pointer));
        let on_plate = of_gangs.or_else(of_shades).or_else(of_turn).or_else(|| return next.as_ref().and_then(|next| return next.sign_at(map, pointer)));
        // Whatever else can be clicked has a card of its own.
        if on_plate.is_some() || !matches!(under, None | Some(Under::Name(_)))
        {
            return on_plate;
        }
        let closed_ground = if are_closed_shown { map.closed.as_slice() } else { &[] };
        let above = closed_sign_at(&closed_words, closed_ground, placed, pointer)
            .or_else(|| return top_note.as_ref().and_then(|note| return note.sign_at(&painter, pointer)))
            .or_else(|| return players.sign_at(pointer))
            .or_else(|| return PaintedSign::among(numbers.covered(), pointer, &hints::map::STOP_NUMBER))
            .or_else(|| return changed.sign_at(pointer));
        let among_marks = || {
            // From afar the shades of the districts stand for the marks.
            let is_seen = !shares.is_instead_of_marks();
            let giver = PaintedSign::among(people.covered().filter(|_| return is_seen), pointer, &hints::map::GIVER_NAME);
            return giver.or_else(|| return landings.sign_at(pointer).filter(|_| return is_seen));
        };
        return above
            .or_else(among_marks)
            .or_else(|| return name.map(|name| return shares.sign_of_name(map, name)))
            .or_else(|| return PaintedSign::among(way.iter().copied(), pointer, &hints::map::ROUTE_LINE));
    });
    let at_player = pointer.filter(|_| return held.is_none());
    let player = players.draw(&painter, false, at_player);
    let useful_spot = if let Some(Under::Useful(spot)) = &under { Some(*spot) } else { None };
    if !useful.are_few()
    {
        useful.draw(&behind, useful_spot);
    }
    further.draw(&behind, map);
    let venue = if let Some(Under::Venue(venue)) = &under { Some(*venue) } else { None };
    if !shares.is_instead_of_marks()
    {
        venues.draw(&painter, map, (&spotlight, venue), false);
    }
    marks.draw(&painter, panel, map, &people, hovered, &spotlight);
    if useful.are_few()
    {
        useful.draw(&behind, useful_spot);
    }
    venues.draw(&painter, map, (&spotlight, venue), true);
    if let Some(next) = &next
    {
        next.draw(&painter, panel.marks_seen);
    }
    draw_closed_labels(&painter, closed_words);
    players.draw_names(&painter);
    changed.draw(ui, &painter, map);
    draw_pointed(&painter, panel, map, |place| return marks.point_of(place), marks.radius());
    MapOnScreen { canvas, placed, small: small.as_ref().map(SmallMap::plate), radius: marks.radius(), has_route: panel.route.is_some() }.remember(ui.ctx());
    numbers.draw(&painter);
    if let Some((route, (leg, presence))) = panel.route.as_ref().zip(asked_leg.now())
    {
        draw_ends(&at_opacity(&painter, presence), map, route, placed, (&numbers, marks.radius(), leg));
    }
    let player = players.draw(&painter, true, at_player).or(player);
    draw_pins(&painter, map, &panel.pins, placed);
    if let Some(ring) = &ring
    {
        ring.draw(&painter, panel, map, &marks, held);
    }

    if response.secondary_clicked()
    {
        let pointer = response.interact_pointer_pos();
        panel.menu_place = pointer.and_then(|pointer| return map.world_at(picture_point(placed, pointer)));
        let hit = match &under
        {
            Some(Under::Mark(Hit::Marker(index)) | Under::Ring(Held::Item(index) | Held::Mark(Hit::Marker(index)))) => map.model.markers.get(*index),
            _ => None,
        };
        panel.menu_marker = hit.map(MarkerKey::of);
    }
    if let Some(place) = panel.menu_place
    {
        let marker = panel.menu_marker.as_ref().and_then(|key| return map.model.markers.iter().find(|marker| return key.is(marker)));
        response.context_menu(|ui| {
            if let Some(marker) = marker
            {
                action = marker_menu(ui, map, marker, panel.pins.hiding(marker)).or(action.take());
                ui.separator();
            }
            action = place_menu(ui, place).or(action.take());
        });
    }
    if response.clicked()
        && !panel.takes_a_place()
        && let Some(Under::Mark(Hit::Bubble(index)) | Under::Ring(Held::Mark(Hit::Bubble(index)))) = &under
    {
        if let Some(bubble) = marks.bubbles.get(*index)
        {
            panel.camera.show_part(canvas, picture_size, bubble.part(), (shown.zoom * BUBBLE_ZOOM).min(BUBBLE_CLOSEST));
        }
    }
    else if response.clicked()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        action = if panel.calibrating
        {
            placed
                .contains(pointer)
                .then(|| return MapAction::PlaceSelected(picture_point(placed, pointer)))
        }
        else if panel.start_asked
        {
            map.world_at(picture_point(placed, pointer)).map(MapAction::StartRouteAt)
        }
        else
        {
            match &under
            {
                Some(Under::Pin(id, _)) => Some(MapAction::SelectPin(*id)),
                Some(Under::Mark(Hit::Marker(marker)) | Under::Ring(Held::Mark(Hit::Marker(marker)))) => Some(MapAction::Select(*marker)),
                Some(Under::Ring(Held::Item(item))) => Some(MapAction::SelectAlone(*item)),
                Some(Under::Further(place)) => map.model.markers.get(place.marker).map(|marker| {
                    return MapAction::BeginAt { place: place.world, marker: MarkerKey::of(marker), goes_there: false };
                }),
                Some(Under::Name(name)) => Some(MapAction::Outline(name.clone())),
                Some(Under::Ground(name)) => Some(MapAction::OutlineToo(name.clone())),
                Some(Under::Shaded(name)) => Some(MapAction::Visit(name.clone())),
                // Beside an icon of the ring, or on the sea with Ctrl held, is no wish.
                Some(Under::Ring(_)) => None,
                // Else the click would take all of them from the map.
                Some(Under::Useful(_)) => None,
                Some(Under::Venue(venue)) => venues.spots.get(*venue).map(|spot| return MapAction::SelectVenue(spot.key())),
                None if is_picking => None,
                Some(Under::Mark(Hit::Bubble(_))) | None => Some(MapAction::Deselect),
            }
        };
    }
    if let Some(place) = pointer.and_then(|pointer| return map.world_at(picture_point(placed, pointer)))
    {
        let share = shares.told(panel, map, map.model.district_at(place));
        place_note(&painter, panel, map, canvas, (place, share), [small.as_ref().map(SmallMap::plate), legend_plate]);
    }
    if let Some((point, text)) = player
    {
        note(&painter, pos2(point.x, point.y - PLAYER_MARK * 2.0), Align2::CENTER_BOTTOM, &text);
    }
    if let Some(note) = top_note
    {
        note.draw(&painter);
    }
    if let Some(sign) = turn_sign
    {
        sign.draw(&painter);
    }
    if let Some(legend) = legend
    {
        let mut faded = painter.clone();
        faded.multiply_opacity(turf_presence);
        draw_turf_legend(ui, &faded, legend);
    }
    if let Some(legend) = shares_legend
    {
        legend.draw(ui, &painter);
    }
    if let Some(sign) = sign
    {
        // A click is still one on what lies under the sign.
        let cursor = if under.is_some() { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Help };
        sign.explain(&response.clone().on_hover_cursor(cursor));
    }
    else
    {
        hover_text(&response, panel, map, (&marks, ring.as_ref(), Some(&venues)), under.filter(|_| return is_told));
    }
    if let Some(clicked) = corner_buttons(ui, panel, map, [canvas, Rect::from_min_size(Pos2::ZERO, picture_size)], &controls)
    {
        action = Some(clicked);
    }
    if let Some(plate) = controls.ground
    {
        let middle = canvas.center();
        ground_switch(ui, panel, map, plate, [(middle.x - placed.left()) / placed.width(), (middle.y - placed.top()) / placed.height()]);
        satellite_status(ui, panel, plate, visible_tiles);
    }
    fold_button(ui, panel, &controls);
    subject_buttons(ui, panel, map, &controls);
    if let Some(small) = small
    {
        small.show(ui, panel, map, (look, asked_leg), canvas);
    }
    return action;
}

/// The items that the pointer is on. A group is none of them: its ring names each.
pub(super) fn items_under(marks: &Marks, held: Option<Held>, hovered: Option<Hit>) -> Vec<usize>
{
    return match (held, hovered)
    {
        (Some(Held::Item(index)), _) => vec![index],
        (None, Some(hit @ Hit::Marker(_))) => marks.items_at(hit),
        _ => Vec::new(),
    };
}

/// Let the list beside the map know what the pointer is on, and find the way that leads
/// there or to what it is on in that list.
pub(super) fn follow_pointer(ui: &egui::Ui, panel: &mut MapPanelState, map: &ShownMap, (canvas, placed): (Rect, Rect), items: Vec<usize>) -> AskedLeg
{
    let items: Vec<MarkerKey> = items.into_iter().filter_map(|index| return map.model.markers.get(index)).map(MarkerKey::of).collect();
    let leg = panel.route.as_ref().and_then(|route| {
        return leg_to(route, panel.pointed.as_slice()).or_else(|| return leg_to(route, &items));
    });
    let way = panel.route.as_ref().zip(leg).and_then(|(route, leg)| return route.ahead().get(leg));
    let is_seen = way.is_some_and(|way| return is_in_sight(canvas, map, way, placed));
    if panel.under_pointer != items
    {
        // The list was drawn before the map.
        ui.ctx().request_repaint();
        panel.under_pointer = items;
    }
    return AskedLeg::follow(ui.ctx(), ui.id().with("asked_leg"), leg, is_seen);
}

/// How many units of the world one point of the screen is wide.
fn units_of_a_point(map: &ShownMap, placed: Rect) -> Option<f64>
{
    let [left, _] = map.world_at(Pos2::ZERO)?;
    let [right, _] = map.world_at(pos2(1.0, 0.0))?;
    return Some((right - left).abs() / f64::from(placed.width().max(1.0)));
}

/// How much closer a click on a bubble goes at the most, and how close.
const BUBBLE_ZOOM: f32 = 3.5;
const BUBBLE_CLOSEST: f32 = 8.0;

/// What to show on the way to where the camera was sent.
pub(super) fn glided_camera(ui: &egui::Ui, panel: &mut MapPanelState) -> MapCamera
{
    if ui.style().animation_time <= 0.0
    {
        panel.glide.arrive();
    }
    let seconds = ui.input(|input| return input.stable_dt).min(LONGEST_STEP);
    let shown = panel.glide.follow(panel.camera, seconds);
    if panel.glide.is_moving(panel.camera)
    {
        ui.ctx().request_repaint();
    }
    return shown;
}

/// The district at a point of the picture, or the city or county around it.
pub(super) fn ground_at(map: &ShownMap, point: Pos2, is_whole: bool) -> Option<String>
{
    let world = map.world_at(point)?;
    let name = if is_whole { map.model.region_at(world) } else { map.model.district_at(world) };
    return name.map(str::to_string);
}

pub(super) fn hover_text(response: &egui::Response, panel: &MapPanelState, map: &ShownMap, (marks, ring, venues): (&Marks, Option<&ItemRing>, Option<&VenueMarks<'_>>), under: Option<Under>)
{
    let response = response.clone();
    if panel.takes_a_place()
    {
        response.on_hover_cursor(egui::CursorIcon::Crosshair);
        return;
    }
    if response.dragged()
    {
        response.on_hover_cursor(egui::CursorIcon::Grabbing);
        return;
    }
    let Some(under) = under else
    {
        return;
    };
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    // The card of what is in a ring stands beside all of it.
    let (under, mark) = match under
    {
        Under::Ring(Held::Mark(hit)) => (Under::Mark(hit), ring.map(ItemRing::room)),
        Under::Ring(_) => (under, ring.map(ItemRing::room)),
        Under::Mark(hit) => (under, marks.room_of(hit)),
        _ => (under, None),
    };
    match under
    {
        Under::Pin(id, text) =>
        {
            at_pointer(&response, ("own pin", id)).explained(said_in_lines(&hints::map::OWN_PIN, &text));
        }
        Under::Further(place) =>
        {
            // The hint itself says what a click does.
            let text = further_text(map, &place);
            let name = text.lines().next().unwrap_or_default();
            at_pointer(&response, "further place").explained(Said::from(&hints::map::FURTHER_PLACE).named(name));
        }
        Under::Useful(spot) =>
        {
            at_pointer(&response, "useful place").explained(said_in_lines(&hints::map::USEFUL_PLACE, &useful_text(map, &spot)));
        }
        Under::Venue(venue) =>
        {
            if let Some((spot, room)) = venues.and_then(|venues| return venues.spots.get(venue).zip(venues.room_of(venue)))
            {
                hint_at_mark(&response, egui::Id::new(("venue", spot.key().category, spot.key().item)), room, |ui| venue_hint(ui, map, spot));
            }
        }
        Under::Mark(Hit::Marker(index)) =>
        {
            if let Some((marker, mark)) = map.model.markers.get(index).zip(mark)
            {
                let note = panel.pins.note(&marker.category, &marker.item_id);
                let hint = if ring.is_some_and(ItemRing::names_all) { named_place_hint } else { marker_hint };
                hint_at_mark(&response, egui::Id::new(("marker", index)), mark, |ui| {
                    hint(ui, map, marker, note);
                    stop_line(ui, map, panel.route.as_ref(), &panel.under_pointer);
                    changed_line(ui, panel, map, marker);
                });
            }
        }
        Under::Mark(Hit::Bubble(index)) =>
        {
            if let Some((bubble, mark)) = marks.bubbles.get(index).zip(mark)
            {
                let front = bubble.spots.first().map(|spot| return spot.front);
                hint_at_mark(&response, egui::Id::new(("bubble", front)), mark, |ui| bubble_hint(ui, map, bubble));
            }
        }
        Under::Ring(Held::Item(index)) =>
        {
            if let Some((marker, room)) = map.model.markers.get(index).zip(mark)
            {
                let note = panel.pins.note(&marker.category, &marker.item_id);
                hint_at_mark(&response, egui::Id::new(("ring item", index)), room, |ui| {
                    item_hint(ui, map, marker, note);
                    stop_line(ui, map, panel.route.as_ref(), &panel.under_pointer);
                    changed_line(ui, panel, map, marker);
                });
            }
        }
        Under::Ring(_) =>
        {}
        // The note in the corner says what is there.
        Under::Shaded(_) =>
        {}
        // With the line under the name, the hand says that it can be clicked.
        Under::Name(_) | Under::Ground(_) =>
        {
            response.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
    }
}

fn move_camera(ui: &egui::Ui, panel: &mut MapPanelState, response: &egui::Response, canvas: Rect, picture: Vec2)
{
    if response.dragged()
    {
        panel.glide.by_hand(&mut panel.camera, |camera| camera.drag(canvas, picture, response.drag_delta()));
    }
    let Some(pointer) = response.hover_pos() else
    {
        return;
    };
    // With Ctrl held two quick clicks pick two places.
    if response.double_clicked() && !ui.input(|input| return input.modifiers.command)
    {
        panel.camera.zoom_about(canvas, picture, pointer, ZOOM_STEP);
        return;
    }
    if let Some(factor) = wheel_factor(ui)
    {
        panel.glide.by_hand(&mut panel.camera, |camera| camera.zoom_about(canvas, picture, pointer, factor));
    }
}

/// How much closer the wheel or two fingers ask to go, while they are moved.
pub(super) fn wheel_factor(ui: &egui::Ui) -> Option<f32>
{
    let (scrolled, pinched) = ui.input(|input| return (input.smooth_scroll_delta.y, input.zoom_delta()));
    let factor = (scrolled * WHEEL_ZOOM).exp() * pinched;
    return ((factor - 1.0).abs() > f32::EPSILON).then_some(factor);
}

pub(super) fn draw_tiles(painter: &egui::Painter, panel: &mut MapPanelState, picture: &Arc<MapPicture>, look: MapLook, placed: Rect)
{
    begin_tiles(painter.ctx(), &mut panel.textures, picture, look);
    paint_tiles(painter, &mut panel.textures, picture, placed);
    panel.textures.finish();
}

/// Before the first picture of a frame, whether one of it is painted or several.
pub(super) fn begin_tiles(context: &egui::Context, textures: &mut MapTextures, picture: &Arc<MapPicture>, look: MapLook)
{
    textures.begin(picture, look);
    if context.style().animation_time <= 0.0
    {
        textures.skip_fade();
    }
}

/// Candidate rows or columns for the clipped part of one axis. Include a neighbour
/// at each edge so rounding at a shared tile boundary agrees with the final rect test.
fn visible_tiles(placed: egui::Rangef, clip: egui::Rangef, pixels: usize) -> std::ops::Range<usize>
{
    let index = |point: f32| {
        // cast: allow the clip lies within the picture and pixel offsets are non-negative
        let offset = ((point - placed.min) / placed.span() * pixels as f32) as usize;
        return offset / TILE_SIDE;
    };
    let first = index(clip.min).saturating_sub(1);
    let end = index(clip.max).saturating_add(2).min(pixels.div_ceil(TILE_SIDE));
    return first..end;
}

/// Paint what of the picture the painter reaches. A second, small picture in the same
/// frame needs only this. Every tile in sight goes into one pass of the graphics card:
/// where they lie on the screen is the camera's, which the shader applies.
pub(super) fn paint_tiles(painter: &egui::Painter, textures: &mut MapTextures, picture: &Arc<MapPicture>, placed: Rect)
{
    let context = painter.ctx();
    let sharpness = context.pixels_per_point();
    let [full_width, _] = picture.size();
    // cast: allow picture and tile sides are far below what an f32 holds exactly
    let level = picture.level_for(placed.width() * sharpness / full_width as f32);
    let [width, height] = picture.level_size(level);
    let area = placed.intersect(painter.clip_rect());
    if area.width() <= 0.0 || area.height() <= 0.0
    {
        return;
    }
    let mut in_sight: Vec<(Pos2, [usize; 2])> = Vec::new();
    let columns = visible_tiles(placed.x_range(), area.x_range(), width);
    for row in visible_tiles(placed.y_range(), area.y_range(), height)
    {
        for column in columns.clone()
        {
            let left = column.saturating_mul(TILE_SIDE);
            let top = row.saturating_mul(TILE_SIDE);
            let right = left.saturating_add(TILE_SIDE).min(width);
            let bottom = top.saturating_add(TILE_SIDE).min(height);
            let corner = |x: usize, y: usize| -> Pos2 {
                // cast: allow picture and tile sides are far below what an f32 holds exactly
                return placed.lerp_inside(vec2(x as f32 / width as f32, y as f32 / height as f32));
            };
            let tile_area = Rect::from_min_max(corner(left, top), corner(right, bottom));
            if tile_area.intersects(area)
            {
                in_sight.push((tile_area.center(), [column, row]));
            }
        }
    }
    // A frame has only so much time for new tiles: the middle gets sharp first.
    let middle = area.center();
    in_sight.sort_by(|(one, _), (other, _)| return one.distance_sq(middle).total_cmp(&other.distance_sq(middle)));
    let mut instances: Vec<TileInstance> = Vec::new();
    let main_photo = picture.ready_level().is_some() && textures.visible_tiles() == [0, 0];
    if main_photo
    {
        textures.focus_level(context, level);
    }
    for (_, [column, row]) in in_sight
    {
        let key = (level, column, row);
        let left = column.saturating_mul(TILE_SIDE);
        let top = row.saturating_mul(TILE_SIDE);
        let right = left.saturating_add(TILE_SIDE).min(width);
        let bottom = top.saturating_add(TILE_SIDE).min(height);
        // cast: allow a tile is 512 pixels a side
        let rect = [left as f32, top as f32, right as f32, bottom as f32];
        let part = textures.part(context, picture, key);
        if let Some((before, share)) = textures.part_before(picture.coarsest(), key)
        {
            instances.push(TileInstance::of(rect, before, 1.0));
            if let Some(new) = part
            {
                instances.push(TileInstance::of(rect, new, share));
            }
        }
        else if let Some(new) = part
        {
            instances.push(TileInstance::of(rect, new, 1.0));
        }
        if main_photo
        {
            textures.keep_detail(key, &mut instances);
        }
    }
    if main_photo
    {
        textures.look_ahead(context, picture, level, placed, area);
    }
    textures.paint(painter, TileBatch {
        area,
        placed,
        level_size: [width, height],
        look: textures.look().grading(),
        opacity: painter.opacity(),
        run: context.cumulative_pass_nr(),
        instances,
    });
    if textures.is_waiting()
    {
        if picture.ready_level().is_some() && textures.waiting_on_painter()
        {
            // Painters wake the window immediately on completion.
            context.request_repaint_after(std::time::Duration::from_millis(50));
        }
        else
        {
            context.request_repaint();
        }
    }
}

/// Where a place on the screen lies in the picture: (0, 0) is its top left
/// corner and (1, 1) its bottom right one.
pub(super) fn picture_point(placed: Rect, screen: Pos2) -> Pos2
{
    return pos2(
        (screen.x - placed.left()) / placed.width(),
        (screen.y - placed.top()) / placed.height(),
    );
}

/// The note in the upper left corner of the map, beside its card.
pub(super) struct TopNote
{
    corner: Pos2,
    widest: f32,
    text: String,
    /// What explains it, where it is more than an answer to what was just clicked.
    hint: Option<&'static Hint>,
}

/// How far the satellite view is, or why there is none.
fn satellite_note(satellite: &SatelliteView) -> Option<String>
{
    if let Some(reason) = satellite.failure()
    {
        return Some(format!("There is no satellite view: {reason}"));
    }
    let share = satellite.share_painted()?;
    return Some(format!("Painting the satellite view from the game's own world, once: {:.0}%", share * 100.0));
}

impl TopNote
{
    /// What is worth saying there, the most urgent first.
    pub(super) fn of(panel: &MapPanelState, map: &ShownMap, (canvas, corner): (Rect, Pos2), windows: &WindowsOverMap) -> Option<Self>
    {
        let markers = &map.model.markers;
        let mut hint = None;
        let text = if let Some(notice) = &panel.notice
        {
            notice.clone()
        }
        else if panel.calibrating
        {
            panel.selected_marker(map).map_or_else(
                || return "Pick a marker in the list first.".to_string(),
                |marker| return format!("Click where \"{}\" belongs.", marker.item_name),
            )
        }
        else if let Some(laid) = laid_in_words(panel)
        {
            hint = Some(&hints::map::LAID_LAND);
            laid
        }
        else if panel.start_asked
        {
            hint = Some(&hints::map::START_ASKED);
            "Where are you in the game? Click there, and the route starts from it.".to_string()
        }
        else if let Some(words) = panel.flight.in_words()
        {
            words
        }
        else if !panel.outlined.is_empty() && !panel.land_shown
        {
            hint = Some(&hints::map::PICKED_PLACES);
            boundary_note(map, &panel.outlined)
        }
        else if !markers.is_empty() && !markers.iter().any(|marker| return marker.world.is_some())
        {
            hint = Some(&hints::map::NO_POSITIONS);
            // Without any marker the sidebar gives the package's own reason.
            "Nothing gives positions for these markers, so they are only listed. The notes on the left say more.".to_string()
        }
        else if panel.is_sharpening()
        {
            "Drawing the map in detail…".to_string()
        }
        else if let Some(note) = satellite_note(&panel.satellite)
        {
            note
        }
        else
        {
            return None;
        };
        let (corner, room) = windows.place_beside_card(corner, canvas)?;
        return Some(Self { corner, widest: room.min(canvas.width() * 0.6), text, hint });
    }

    pub(super) fn sign_at(&self, painter: &egui::Painter, pointer: Pos2) -> Option<PaintedSign>
    {
        return PaintedSign::among(std::iter::once(self.plate(painter)), pointer, self.hint?);
    }

    pub(super) fn plate(&self, painter: &egui::Painter) -> Rect
    {
        return note_plate(painter, self.corner, Align2::LEFT_TOP, &self.text, self.widest);
    }

    pub(super) fn draw(&self, painter: &egui::Painter)
    {
        note_within(painter, self.corner, Align2::LEFT_TOP, &self.text, self.widest);
    }
}

#[cfg(test)]
mod tests;
