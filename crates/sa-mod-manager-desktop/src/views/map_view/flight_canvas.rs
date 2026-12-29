//! The world in three dimensions in the place of the map, with the marks, names, colours and
//! buttons that the map has. The camera of the map says what is seen, so whatever moves the
//! map moves this view as well; here it is turned and leaned besides.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};

use super::MapAction;
use super::canvas::{PLAYER_MARK, PlayerMarks, TopNote, Under, glided_camera, ground_at, hover_text, place_note};
use super::category_spotlight::opacity_behind;
use super::changed_places::ChangedPlaces;
use super::closed_areas::{closed_color, closed_labels_where, closed_sign_among, draw_barrier, draw_closed_labels};
use super::colored_ground::ground_paint;
use super::district_shares::{DistrictShares, SharesLegend, shaded_ground};
use super::floating_windows::WindowsOverMap;
use super::ground_overlays::{draw_turf_legend, is_turf_in_view, turf_legend};
use super::ground_switch::ground_switch;
use super::keys::map_keys;
use super::laid_land::draw_laid_on_ground;
use super::lettering::{NameChoice, draw_district_names, note};
use super::name_motion::NameMotion;
use super::markers::{Hit, Marks};
use super::name_room::Obstacles;
use super::on_the_ground::{draw_outlines_on_ground, draw_pointed_on_ground, draw_route_on_ground};
use super::own_pins::{draw_pins_where, pin_at_where, pin_text};
use super::painted_sign::PaintedSign;
use super::person_names::PersonNames;
use super::small_map::SmallMap;
use super::stop_numbers::StopNumbers;
use super::view_controls::{ControlPlates, corner_buttons, fold_button, subject_buttons};
use super::asked_leg::AskedLeg;
use super::super::hints;
use super::super::super::theme::colors;
use super::super::super::window::{DistrictLabel, Flown, MapCamera, MapLook, MapPanelState, ShownMap};
use crate::capabilities::world_map::ClosedArea;
use crate::capabilities::world_map::pins::MapPin;
use self::by_hand::{fly_by_hand, menu};
use self::compass::{compass, compass_plate};

pub(super) use self::sight::{Sight, away};

mod by_hand;
mod compass;
mod sight;

/// So many metres are seen from the lower to the upper edge from as close as one can go.
const CLOSEST: f32 = 45.0;
/// A mark stands on a stem of this many points above its place.
const STEM: f32 = 26.0;
/// What is done has a stem as well when it is seen from no farther away than this.
const STEMS_OF_DONE: f32 = 1600.0;
/// A mark so close to the player's dot gives way to it, upwards by this much.
const BESIDE_PLAYER: f32 = 34.0;
const ABOVE_PLAYER: f32 = 34.0;
/// What is further away than so many times the place in the middle has no mark: all of them
/// would stand on each other below the horizon.
const MARKED: f32 = 4.0;
const NAMED: f32 = 6.0;
/// A step of the camera is no longer than this, however long the last picture took.
const LONGEST_STEP: f32 = 0.05;
const STEM_COLOR: Color32 = Color32::from_rgba_premultiplied(10, 12, 16, 170);
/// A click on several marks comes so much closer.
const BUBBLE_ZOOM: f32 = 3.5;

/// Let the world come while the map is still shown: there would be nothing to see of it yet.
pub(super) fn bring_the_world(ui: &egui::Ui, panel: &mut MapPanelState, canvas: Rect)
{
    if let Some(taking) = panel.flight.take_unseen(ui.ctx(), canvas)
    {
        ui.painter_at(canvas).add(taking);
    }
}

pub(super) fn flight_canvas(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let canvas = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(canvas, egui::Sense::click_and_drag());
    ui.painter_at(canvas).rect_filled(canvas, 0.0, colors(ui).sunken);
    let picture = map.picture_size()?;
    let controls = ControlPlates::on(canvas, map);
    let mut action = None;
    if let Some(flown) = panel.flight.world().cloned()
    {
        // One can go closer than to the picture of the map.
        let metres = flown.sides().y / picture.y;
        panel.camera.closest_pixel = canvas.height() / CLOSEST * metres;
        panel.stay_home(map, canvas, picture);
        action = if panel.is_covered { None } else { map_keys(ui, panel, canvas, picture) };
        panel.fit_if_wanted(map, canvas, picture);
        panel.outline_if_wanted(map, canvas, picture);
        let shown = glided_camera(ui, panel);
        let clicked = seen_world(ui, panel, map, (&flown, &response, shown, picture), &controls);
        action = clicked.or(action);
    }
    action = corner_buttons(ui, panel, map, [canvas, Rect::from_min_size(Pos2::ZERO, picture)], &controls).or(action);
    if let Some(plate) = controls.ground
    {
        let middle = panel.camera.center;
        ground_switch(ui, panel, map, plate, [middle.x, middle.y]);
    }
    fold_button(ui, panel, &controls);
    subject_buttons(ui, panel, map, &controls);
    return action;
}

fn seen_world(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, (flown, response, shown, picture): (&Arc<Flown>, &egui::Response, MapCamera, Vec2), controls: &ControlPlates) -> Option<MapAction>
{
    let canvas = response.rect;
    let painter = ui.painter_at(canvas);
    let placed = shown.placed(canvas, picture);
    let high = canvas.height() / placed.height() * flown.sides().y;
    if ui.style().animation_time <= 0.0
    {
        panel.flight.arrive();
    }
    let seconds = ui.input(|input| return input.stable_dt).min(LONGEST_STEP);
    let is_turning = panel.flight.step(seconds);
    let (camera, is_moving) = panel.flight.camera(shown.center, high, seconds)?;
    if is_turning || is_moving
    {
        ui.ctx().request_repaint();
    }
    let shares = DistrictShares::follow(ui.ctx(), panel, map, (placed, canvas));
    let paint = ground_paint(panel, map, flown, &shares);
    painter.add(flown.picture(ui.ctx(), canvas, camera, paint));
    panel.flight.show_as(camera, canvas.size());
    let sight = Sight { flown, camera, seen: camera.seen(canvas.width() / canvas.height()), canvas };
    fly_by_hand(ui, panel, response, &sight, picture);

    panel.marks_seen = opacity_behind(ui.ctx(), panel.is_about_session() || panel.land_shown).min(shares.marks_seen());
    let are_marks_seen = !shares.is_instead_of_marks();
    let look = MapLook::of(false, true);
    // One colour on the ground at a time, as on the map.
    let is_free = !panel.shares_shown && !panel.land_shown;
    let closed = if is_free && !panel.closed_hidden { map.closed.as_slice() } else { &[] };
    let barriers: Vec<(Pos2, &ClosedArea)> = closed
        .iter()
        .flat_map(|shape| return shape.barriers.iter().map(move |barrier| return (*barrier, &*shape.area)))
        .filter_map(|(barrier, area)| return Some((sight.on_screen(flown.on_top(barrier))?, area)))
        .collect();
    for (point, area) in &barriers
    {
        draw_barrier(&painter, *point, closed_color(area));
    }

    let windows = WindowsOverMap::of(ui.ctx(), panel, map);
    let small = SmallMap::over_ground(ui, panel, map, (canvas, sight.ground_in_view()), &windows);
    let small_plate = small.as_ref().map(SmallMap::plate);
    let needle = compass_plate(controls);
    let seen_at = |height: egui::Rangef| return SmallMap::seen_beside(small.as_ref(), windows.seen_beside_card(canvas, height), height);
    let turf = map.model.territories.as_ref().filter(|_| return is_free && !panel.turf_hidden && is_turf_in_view(&map.turf, placed, canvas));
    let gangs = turf.zip(windows.floor(canvas)).and_then(|(turf, floor)| return turf_legend(ui, &painter, turf, floor, seen_at));
    let shades = windows.floor(canvas).and_then(|floor| return SharesLegend::of(ui, &painter, (&shares, panel.subject(map)), floor, seen_at));
    let legend_plate = shades.as_ref().map(|legend| return legend.plate).or(gangs.as_ref().map(|legend| return legend.plate));
    let top_note = TopNote::of(panel, map, (canvas, controls.beside_upper_left()), &windows);
    let plates: Vec<Rect> = controls.all().into_iter().chain(windows.all()).chain(small_plate).chain(legend_plate).chain(top_note.iter().map(|note| return note.plate(&painter))).chain([needle]).collect();

    let live = panel.live.mark();
    let on_ground = |world: [f64; 2]| return sight.on_screen(flown.on_top(map.place_of(world)?));
    let dots: Vec<Pos2> = map.model.players.iter().filter_map(|player| return on_ground(live.map_or(player.world, |live| return live.world))).collect();
    // The foot and the head of what stands at a place of the map, and how far away that is.
    let standing = |at: Pos2| {
        let (base, depth) = sight.on_canvas(flown.on_top(at))?;
        if depth > camera.distance * MARKED
        {
            return None;
        }
        // The stem is as long on the screen wherever it stands. Beside the player it stands
        // higher, or one of them would cover the other.
        let point = canvas.lerp_inside(base.to_vec2());
        let is_beside = dots.iter().any(|dot| return dot.distance(point) < BESIDE_PLAYER);
        let stem = STEM * camera.tilt.sin() + if is_beside { ABOVE_PLAYER } else { 0.0 };
        return Some((base, pos2(base.x, base.y - stem / canvas.height()), depth / camera.distance));
    };
    let stems = RefCell::new(Vec::new());
    let above = |at: Pos2| {
        let (base, top, away) = standing(at)?;
        stems.borrow_mut().push([base, top]);
        return Some((top, away));
    };
    draw_laid_on_ground(&painter, panel, map, &sight);
    draw_outlines_on_ground(&painter, &panel.outlined, &sight);
    if let Some(route) = &panel.route
    {
        draw_route_on_ground(&painter, map, route, &sight);
    }
    let marks = Marks::lay_out(panel, map, placed, shown.zoom).seen_through(canvas, above);
    let on_screen = |at: Pos2| return canvas.lerp_inside(at.to_vec2());
    // From high up those of all that is done would be a forest.
    let are_done_marked = camera.distance < STEMS_OF_DONE;
    let spots = marks.spots.iter().filter(|spot| return are_done_marked || !spot.is_done).map(|spot| return spot.at);
    let marked: BTreeSet<[u32; 2]> = spots.chain(marks.bubbles.iter().map(|bubble| return bubble.middle)).filter(|_| return are_marks_seen).map(|at| return [at.x.to_bits(), at.y.to_bits()]).collect();
    let stem_color = STEM_COLOR.gamma_multiply(panel.marks_seen);
    for [base, top] in stems.into_inner().into_iter().filter(|[_, top]| return marked.contains(&[top.x.to_bits(), top.y.to_bits()]))
    {
        painter.line_segment([on_screen(base), on_screen(top)], Stroke::new(2.0_f32, stem_color));
        painter.circle_filled(on_screen(base), 2.5, stem_color);
    }
    let changed = ChangedPlaces::lay_out_where(canvas, panel, map, |at| return standing(at).map(|(_, top, _)| return on_screen(top)), marks.radius());
    // Names need not go around marks that nobody sees.
    let covered = if are_marks_seen { marks.covered(canvas) } else { Vec::new() };
    let mut obstacles = Obstacles { marks: covered, plates, faint: marks.below_names(canvas).collect() };
    obstacles.marks.extend(changed.covered());
    // The player's mark lies over the names, so they stand beside it.
    let without_players = obstacles.marks.len();
    obstacles.marks.extend(dots.iter().map(|dot| return Rect::from_center_size(*dot, Vec2::splat(BESIDE_PLAYER * 1.5))));
    let people = PersonNames::lay_out(&painter, &marks, map, &obstacles);
    obstacles.marks.truncate(without_players);
    obstacles.marks.extend(people.covered().filter(|_| return are_marks_seen));
    let players = PlayerMarks::lay_out_where(&painter, (map, live), on_ground, (&obstacles.marks, &[], &obstacles.plates));
    obstacles.plates.extend(players.covered());
    let numbers = panel.route.as_ref().map(|route| {
        return StopNumbers::lay_out_where(&painter, route, (marks.radius(), usize::MAX), |world| return sight.on_screen(flown.on_top(map.place_of(world)?)));
    });
    obstacles.marks.extend(numbers.iter().flat_map(StopNumbers::covered));
    let notices = closed_labels_where(&painter, closed, |place| return sight.on_screen(flown.on_street(place)), &obstacles);
    obstacles.plates.extend(notices.iter().map(|notice| return notice.plate));

    let pointer = response.hover_pos().filter(|pointer| return !controls.all().iter().chain([&needle]).any(|plate| return plate.contains(*pointer)));
    let place = pointer.and_then(|pointer| return sight.under(pointer));
    // With Ctrl held the pointer picks ground, whatever stands on it.
    let held_keys = ui.input(|input| return input.modifiers);
    let is_picking = (held_keys.command || panel.land_shown) && !panel.takes_a_place() && !response.dragged();
    let ground = place.and_then(|place| return ground_at(map, place, held_keys.shift != panel.land_shown));
    let shaded = place.filter(|_| return !are_marks_seen && !is_picking && !panel.takes_a_place()).and_then(|place| return shaded_ground(map, &shares, place));
    let pointed_ground = ground.as_deref().filter(|_| return is_picking || panel.boundaries_shown).or(shaded);
    draw_pointed_on_ground(&painter, map, pointed_ground, &sight);
    let hovered = pointer.filter(|_| return !is_picking && are_marks_seen).and_then(|pointer| return marks.at(pointer));
    let pin_place = |pin: &MapPin| return sight.on_screen(flown.on_top(map.place_of(pin.world)?));
    let pin = pointer.filter(|_| return !is_picking).and_then(|pointer| return pin_at_where(&panel.pins, pointer, pin_place)).map(|pin| return Under::Pin(pin.id, pin_text(pin)));
    let under = pin.or(hovered.map(Under::Mark));

    // Below the names, as on the map.
    marks.draw_done(&painter, panel, map, hovered);
    let names = names_in_sight(map, &sight);
    let picked: Vec<&str> = panel.outlined.iter().map(|area| return area.name.as_str()).collect();
    let choice = NameChoice {
        outlined: &picked,
        pointer: pointer.filter(|_| return under.is_none() && !panel.takes_a_place()),
        only_outlined: panel.names_hidden,
        figures: Some(&shares.figures),
    };
    let motion = NameMotion::follow(ui.ctx(), ui.id().with("flight_names"), 0);
    let name = draw_district_names(&painter, &names, canvas, &obstacles, look, (choice, motion));
    let under = match under.or_else(|| return name.map(|(name, _)| return Under::Name(name.to_string())))
    {
        Some(Under::Name(name)) if is_picking => Some(Under::Ground(name)),
        None if is_picking => ground.map(Under::Ground),
        None => shaded.map(|name| return Under::Shaded(name.to_string())),
        under => under,
    };
    marks.draw(&painter, panel, map, &people, hovered);
    changed.draw(ui, &painter, map);
    if let Some(numbers) = &numbers
    {
        numbers.draw(&painter);
    }
    let of_closed = pointer.filter(|_| return !matches!(under, Some(Under::Mark(_) | Under::Pin(..)))).and_then(|pointer| return closed_sign_among(&notices, barriers.iter().copied(), pointer));
    draw_closed_labels(&painter, notices);
    let at_player = pointer.filter(|_| return hovered.is_none());
    let told = players.draw(&painter, false, at_player).or(players.draw(&painter, true, at_player));
    players.draw_names(&painter);
    if let Some((point, text)) = told
    {
        note(&painter, pos2(point.x, point.y - PLAYER_MARK * 2.0), Align2::CENTER_BOTTOM, &text);
    }
    draw_pins_where(&painter, &panel.pins, pin_place);
    if let Some(world) = place.and_then(|place| return map.world_at(place))
    {
        let share = shares.told(panel, map, map.model.district_at(world));
        place_note(&painter, panel, map, canvas, (world, share), [small_plate, legend_plate]);
    }

    let sign = pointer.filter(|_| return !response.dragged() && !panel.takes_a_place()).and_then(|pointer| {
        let of_gangs = gangs.as_ref().zip(turf).and_then(|(legend, turf)| return legend.sign_at(turf, pointer));
        let of_shades = || return PaintedSign::among(shades.iter().map(|legend| return legend.plate), pointer, &hints::map::SHARES_SCALE);
        let of_note = || return top_note.as_ref().and_then(|note| return note.sign_at(&painter, pointer));
        let of_name = || return name.filter(|_| return matches!(under, Some(Under::Name(_)))).map(|name| return shares.sign_of_name(map, name));
        return of_gangs.or_else(of_shades).or_else(of_note).or(of_closed).or_else(of_name);
    });
    if let Some(note) = top_note
    {
        note.draw(&painter);
    }
    if let Some(legend) = gangs
    {
        draw_turf_legend(ui, &painter, legend);
    }
    if let Some(legend) = shades
    {
        legend.draw(ui, &painter);
    }
    if let Some(sign) = sign
    {
        let cursor = if under.is_some() { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Help };
        sign.explain(&response.clone().on_hover_cursor(cursor));
    }
    else
    {
        hover_text(response, panel, map, (&marks, None, None), under.clone());
    }
    compass(ui, panel, needle);
    if let Some(small) = small
    {
        small.show(ui, panel, map, (look, AskedLeg::default()), canvas);
    }
    let chosen = menu(panel, map, response, &sight, hovered);
    if !response.clicked()
    {
        return chosen;
    }
    if panel.start_asked
    {
        let place = response.interact_pointer_pos().and_then(|pointer| return sight.under(pointer));
        return place.and_then(|place| return map.world_at(place)).map(MapAction::StartRouteAt);
    }
    return match under
    {
        Some(Under::Pin(id, _)) => Some(MapAction::SelectPin(id)),
        Some(Under::Mark(Hit::Marker(marker))) => Some(MapAction::Select(marker)),
        Some(Under::Mark(Hit::Bubble(index))) =>
        {
            if let Some(bubble) = marks.bubbles.get(index)
            {
                panel.camera.show_part(canvas, picture, bubble.part(), shown.zoom * BUBBLE_ZOOM);
            }
            None
        }
        Some(Under::Name(name)) => Some(MapAction::Outline(name)),
        Some(Under::Ground(name)) => Some(MapAction::OutlineToo(name)),
        Some(Under::Shaded(name)) => Some(MapAction::Visit(name)),
        None if is_picking => None,
        _ => Some(MapAction::Deselect),
    };
}

/// The names of the districts as large as they lie on the ground there.
fn names_in_sight(map: &ShownMap, sight: &Sight<'_>) -> Vec<DistrictLabel>
{
    let sides = sight.flown.sides();
    let [wide, high] = sight.seen.reach;
    let label = |district: &DistrictLabel| {
        let (middle, depth) = sight.on_canvas(sight.flown.on_street(district.middle))?;
        // Leaning over, the ground is seen from the side.
        let flat = sight.camera.tilt.cos().max(0.35);
        let size = vec2(district.size.x * sides.x / (2.0 * depth * wide), district.size.y * sides.y / (2.0 * depth * high) * flat);
        return (depth < sight.camera.distance * NAMED).then(|| return DistrictLabel { name: district.name.clone(), middle, size, is_region: district.is_region });
    };
    return map.districts.iter().filter_map(label).collect();
}

#[cfg(test)]
mod tests;
