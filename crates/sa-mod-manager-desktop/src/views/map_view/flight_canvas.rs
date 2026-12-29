//! The world in three dimensions in the place of the map, with the marks, names and buttons
//! that the map has. The camera of the map says what is seen, so whatever moves the map moves
//! this view as well; here it is turned and leaned besides.

use std::cell::RefCell;
use std::collections::BTreeSet;

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use sa_mod_manager_world_flight::{Camera, Progress, Seen};

use super::MapAction;
use super::canvas::{PLAYER_MARK, PlayerMarks, Under, glided_camera, hover_text, wheel_factor};
use super::closed_areas::{closed_color, draw_barrier};
use super::colored_ground::ground_paint;
use super::ground_switch::ground_switch;
use super::keys::map_keys;
use super::lettering::{NameChoice, draw_district_names, note, note_within};
use super::name_motion::NameMotion;
use super::markers::{Hit, Marks};
use super::name_room::Obstacles;
use super::on_the_ground::{draw_outlines_on_ground, draw_route_on_ground};
use super::own_pins::{draw_pins_where, marker_menu, pin_at_where, pin_text, place_menu};
use super::person_names::PersonNames;
use super::stop_numbers::StopNumbers;
use super::view_controls::{ControlPlates, corner_buttons, fold_button};
use super::super::hint::Explained;
use super::super::hints;
use super::super::super::theme::{self, colors};
use super::super::super::window::{DistrictLabel, Flown, MapCamera, MapLook, MapPanelState, MarkerKey, ShownMap};
use crate::capabilities::world_map::pins::MapPin;

/// So far a drag of one point turns and leans the camera.
const TURN: f32 = 0.0055;
const LEAN: f32 = 0.0045;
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
const COMPASS: f32 = 44.0;
/// How far the compass is from the edges of the canvas: beside the buttons for closer and
/// farther away.
const COMPASS_PLACE: Vec2 = Vec2::new(92.0, 36.0);
const NORTH: Color32 = Color32::from_rgb(235, 84, 76);

/// How far one point is from another one, on both axes.
pub(super) fn away(from: Pos2, to: Pos2) -> Vec2
{
    return vec2(to.x - from.x, to.y - from.y);
}

/// The point that is so many times `way` away from another one.
fn along(from: Pos2, way: Vec2, times: f32) -> Pos2
{
    return pos2(from.x + way.x * times, from.y + way.y * times);
}

/// What the camera sees, and where that is on the screen.
pub(super) struct Sight<'a>
{
    pub(super) flown: &'a Flown,
    pub(super) camera: Camera,
    seen: Seen,
    canvas: Rect,
}

impl Sight<'_>
{
    /// Where a place of the world is on the canvas, 0 to 1 on both axes, and how far away.
    fn on_canvas(&self, place: [f32; 3]) -> Option<(Pos2, f32)>
    {
        let ([x, y], depth) = self.seen.on_picture(place)?;
        return ((-0.2..1.2).contains(&x) && (-0.2..1.2).contains(&y)).then(|| return (pos2(x, y), depth));
    }

    /// The point of the screen a place of the world is at, for a line that may leave the canvas.
    pub(super) fn on_screen(&self, place: [f32; 3]) -> Option<Pos2>
    {
        let ([x, y], _) = self.seen.on_picture(place)?;
        return ((-3.0..4.0).contains(&x) && (-3.0..4.0).contains(&y)).then(|| return self.canvas.lerp_inside(vec2(x, y)));
    }

    /// The place of the map under a point of the screen: what stands there, or the flat ground.
    fn under(&self, screen: Pos2) -> Option<Pos2>
    {
        let at = [(screen.x - self.canvas.left()) / self.canvas.width(), (screen.y - self.canvas.top()) / self.canvas.height()];
        let met = self.flown.heights().met(self.seen.eye, self.seen.through(at), self.camera.distance * 6.0);
        let place = met.or_else(|| return self.level_under(at))?;
        return Some(self.flown.on_map([place[0], place[1]]));
    }

    fn level_under(&self, at: [f32; 2]) -> Option<[f32; 3]>
    {
        return self.seen.on_level(at, self.camera.target[2]);
    }

    /// How far the ground goes by, on the map, when the pointer drags it so far.
    fn dragged(&self, pointer: Pos2, by: Vec2) -> Option<Vec2>
    {
        let part = |screen: Pos2| return [(screen.x - self.canvas.left()) / self.canvas.width(), (screen.y - self.canvas.top()) / self.canvas.height()];
        let on_map = |screen: Pos2| return self.level_under(part(screen)).map(|[x, y, _]| return self.flown.on_map([x, y]));
        let moved = away(on_map(along(pointer, by, -1.0))?, on_map(pointer)?);
        // Close to the horizon a point is a kilometre wide.
        let most = self.camera.distance * 1.5 / self.flown.sides().min_elem();
        let shorter = (most / moved.length().max(f32::MIN_POSITIVE)).min(1.0);
        return Some(vec2(moved.x * shorter, moved.y * shorter));
    }
}

pub(super) fn flight_canvas(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let canvas = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(canvas, egui::Sense::click_and_drag());
    let painter = ui.painter_at(canvas);
    painter.rect_filled(canvas, 0.0, colors(ui).sunken);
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
        let clicked = seen_world(ui, panel, map, (&flown, &response, shown, picture));
        action = clicked.or(action);
    }
    if let Some(words) = state_in_words(panel)
    {
        note_within(&painter, controls.beside_upper_left(), Align2::LEFT_TOP, &words, canvas.width() * 0.6);
    }
    action = corner_buttons(ui, panel, map, [canvas, Rect::from_min_size(Pos2::ZERO, picture)], &controls).or(action);
    if let Some(plate) = controls.ground
    {
        let middle = panel.camera.center;
        ground_switch(ui, panel, map, plate, [middle.x, middle.y]);
    }
    fold_button(ui, panel, &controls);
    return action;
}

fn state_in_words(panel: &MapPanelState) -> Option<String>
{
    if let Some(reason) = panel.flight.failure()
    {
        return Some(format!("There is no 3D view: {reason}"));
    }
    return match panel.flight.progress()?
    {
        Progress::FromAfar(share) => Some(format!("Reading the world out of the game's files: {:.0}%", share * 100.0)),
        Progress::Near => Some("Reading what is near\u{2026}".to_string()),
        Progress::Done => None,
    };
}

fn seen_world(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, (flown, response, shown, picture): (&std::sync::Arc<Flown>, &egui::Response, MapCamera, Vec2)) -> Option<MapAction>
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
    let paint = ground_paint(panel, map, flown);
    panel.flight.show_as(camera, canvas.size());
    painter.add(flown.picture(ui.ctx(), canvas, camera, paint));
    let sight = Sight { flown, camera, seen: camera.seen(canvas.width() / canvas.height()), canvas };
    fly_by_hand(ui, panel, response, &sight, picture);

    // On the map they can stand back behind something else.
    panel.marks_seen = 1.0;
    let look = MapLook::of(false, true);
    if !panel.closed_hidden && !panel.shares_shown && !panel.land_shown
    {
        for shape in map.closed.iter()
        {
            for point in shape.barriers.iter().filter_map(|barrier| return sight.on_screen(flown.on_top(*barrier)))
            {
                draw_barrier(&painter, point, closed_color(&shape.area));
            }
        }
    }
    let live = panel.live.mark();
    let on_ground = |world: [f64; 2]| return sight.on_screen(flown.on_top(map.place_of(world)?));
    let dots: Vec<Pos2> = map.model.players.iter().filter_map(|player| return on_ground(live.map_or(player.world, |live| return live.world))).collect();
    let stems = RefCell::new(Vec::new());
    let above = |at: Pos2| {
        let place = flown.on_top(at);
        let (base, depth) = sight.on_canvas(place)?;
        if depth > camera.distance * MARKED
        {
            return None;
        }
        // The stem is as long on the screen wherever it stands.
        // Beside the player it stands higher, or one of them would cover the other.
        let point = canvas.lerp_inside(base.to_vec2());
        let is_beside = dots.iter().any(|dot| return dot.distance(point) < BESIDE_PLAYER);
        let stem = STEM * camera.tilt.sin() + if is_beside { ABOVE_PLAYER } else { 0.0 };
        let top = pos2(base.x, base.y - stem / canvas.height());
        stems.borrow_mut().push([base, top]);
        return Some((top, depth / camera.distance));
    };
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
    let standing: BTreeSet<[u32; 2]> = spots.chain(marks.bubbles.iter().map(|bubble| return bubble.middle)).map(|at| return [at.x.to_bits(), at.y.to_bits()]).collect();
    for [base, top] in stems.into_inner().into_iter().filter(|[_, top]| return standing.contains(&[top.x.to_bits(), top.y.to_bits()]))
    {
        painter.line_segment([on_screen(base), on_screen(top)], Stroke::new(2.0_f32, STEM_COLOR));
        painter.circle_filled(on_screen(base), 2.5, STEM_COLOR);
    }
    let mut obstacles = Obstacles { marks: marks.covered(canvas), plates: ControlPlates::on(canvas, map).all(), faint: marks.below_names(canvas).collect() };
    let people = PersonNames::lay_out(&painter, &marks, map, &obstacles);
    obstacles.marks.extend(people.covered());
    let players = PlayerMarks::lay_out_where(&painter, (map, live), on_ground, (&obstacles.marks, &[], &obstacles.plates));
    obstacles.plates.extend(players.covered());
    let numbers = panel.route.as_ref().map(|route| {
        return StopNumbers::lay_out_where(&painter, route, (marks.radius(), usize::MAX), |world| return sight.on_screen(flown.on_top(map.place_of(world)?)));
    });
    obstacles.marks.extend(numbers.iter().flat_map(StopNumbers::covered));
    let pointer = response.hover_pos().filter(|pointer| return !ControlPlates::on(canvas, map).all().iter().any(|plate| return plate.contains(*pointer)));
    let hovered = pointer.and_then(|pointer| return marks.at(pointer));
    // Below the names, as on the map.
    marks.draw_done(&painter, panel, map, hovered);
    let names = names_in_sight(map, &sight);
    let picked: Vec<&str> = panel.outlined.iter().map(|area| return area.name.as_str()).collect();
    let choice = NameChoice { outlined: &picked, pointer: None, only_outlined: panel.names_hidden, figures: None };
    let motion = NameMotion::follow(ui.ctx(), ui.id().with("flight_names"), 0);
    draw_district_names(&painter, &names, canvas, &obstacles, look, (choice, motion));
    marks.draw(&painter, panel, map, &people, hovered);
    if let Some(numbers) = &numbers
    {
        numbers.draw(&painter);
    }
    let at_player = pointer.filter(|_| return hovered.is_none());
    let told = players.draw(&painter, false, at_player).or(players.draw(&painter, true, at_player));
    players.draw_names(&painter);
    if let Some((point, text)) = told
    {
        note(&painter, pos2(point.x, point.y - PLAYER_MARK * 2.0), Align2::CENTER_BOTTOM, &text);
    }
    let pin_place = |pin: &MapPin| return sight.on_screen(flown.on_top(map.place_of(pin.world)?));
    draw_pins_where(&painter, &panel.pins, pin_place);
    compass(ui, panel, canvas);
    let pin = pointer.and_then(|pointer| return pin_at_where(&panel.pins, pointer, pin_place)).map(|pin| return (pin.id, pin_text(pin)));
    let under = pin.clone().map(|(id, text)| return Under::Pin(id, text)).or(hovered.map(Under::Mark));
    hover_text(response, panel, map, (&marks, None, None), under);
    let chosen = menu(panel, map, response, &sight, hovered);
    if !response.clicked()
    {
        return chosen;
    }
    if let Some((id, _)) = pin.filter(|_| return !panel.start_asked)
    {
        return Some(MapAction::SelectPin(id));
    }
    return match hovered
    {
        _ if panel.start_asked =>
        {
            let place = response.interact_pointer_pos().and_then(|pointer| return sight.under(pointer));
            place.and_then(|place| return map.world_at(place)).map(MapAction::StartRouteAt)
        }
        Some(Hit::Marker(marker)) => Some(MapAction::Select(marker)),
        Some(Hit::Bubble(index)) =>
        {
            if let Some(bubble) = marks.bubbles.get(index)
            {
                panel.camera.show_part(canvas, picture, bubble.part(), shown.zoom * 3.5);
            }
            None
        }
        None => Some(MapAction::Deselect),
    };
}

/// What the other button offers where it is clicked without a drag, as on the map.
fn menu(panel: &mut MapPanelState, map: &ShownMap, response: &egui::Response, sight: &Sight<'_>, hovered: Option<Hit>) -> Option<MapAction>
{
    if response.secondary_clicked()
    {
        panel.menu_place = response.interact_pointer_pos().and_then(|pointer| return sight.under(pointer)).and_then(|place| return map.world_at(place));
        let hit = if let Some(Hit::Marker(marker)) = hovered { map.model.markers.get(marker) } else { None };
        panel.menu_marker = hit.map(MarkerKey::of);
    }
    let place = panel.menu_place?;
    let marker = panel.menu_marker.as_ref().and_then(|key| return map.model.markers.iter().find(|marker| return key.is(marker)));
    let mut action = None;
    response.context_menu(|ui| {
        if let Some(marker) = marker
        {
            action = marker_menu(ui, map, marker, panel.pins.hiding(marker));
            ui.separator();
        }
        action = place_menu(ui, place).or(action.take());
    });
    return action;
}

/// Drag to go, with the other button to turn and lean, and the wheel to come closer to what
/// the pointer is on.
fn fly_by_hand(ui: &egui::Ui, panel: &mut MapPanelState, response: &egui::Response, sight: &Sight<'_>, picture: Vec2)
{
    let moved = response.drag_delta();
    let is_turned = response.dragged_by(egui::PointerButton::Secondary)
        || response.dragged_by(egui::PointerButton::Middle)
        || (response.dragged_by(egui::PointerButton::Primary) && ui.input(|input| return input.modifiers.shift));
    if is_turned
    {
        panel.flight.lean(moved.x * TURN, -moved.y * LEAN);
    }
    else if response.dragged()
        && let Some(by) = response.interact_pointer_pos().and_then(|pointer| return sight.dragged(pointer, moved))
    {
        go(panel, (response.rect, picture), by);
    }
    let turned = ui.input(|input| return [(egui::Key::Q, -1.0), (egui::Key::E, 1.0)].iter().filter(|(key, _)| return input.key_down(*key)).map(|(_, way)| return *way).sum::<f32>());
    if turned.abs() > 0.0 && !panel.is_covered && ui.memory(|memory| return memory.focused().is_none())
    {
        panel.flight.lean(turned * ui.input(|input| return input.stable_dt).min(LONGEST_STEP) * 1.6, 0.0);
        ui.ctx().request_repaint();
    }
    let Some(pointer) = response.hover_pos() else
    {
        return;
    };
    let factor = if response.double_clicked() { Some(2.0) } else { wheel_factor(ui) };
    if let Some(factor) = factor
    {
        let held = sight.under(pointer);
        let middle = panel.camera.center;
        panel.glide.by_hand(&mut panel.camera, |camera| camera.zoom_about(response.rect, picture, response.rect.center(), factor));
        if let Some(held) = held
        {
            let (part, way) = (1.0 - 1.0 / factor, away(held, middle));
            go(panel, (response.rect, picture), vec2(way.x * part, way.y * part));
        }
    }
}

/// Let the ground go by, by so much of the map.
fn go(panel: &mut MapPanelState, (canvas, picture): (Rect, Vec2), by: Vec2)
{
    panel.glide.by_hand(&mut panel.camera, |camera| {
        let size = camera.placed(canvas, picture).size();
        camera.drag(canvas, picture, vec2(by.x * size.x, by.y * size.y));
    });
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

/// Shows where north is. A click turns that up again.
fn compass(ui: &mut egui::Ui, panel: &mut MapPanelState, canvas: Rect)
{
    let middle = along(canvas.right_bottom(), COMPASS_PLACE, -1.0);
    let plate = Rect::from_center_size(middle, Vec2::splat(COMPASS));
    let response = ui.interact(plate, ui.id().with("flight_compass"), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, hints::map::COMPASS.name));
    let heading = panel.flight.pose().heading;
    let colors = colors(ui);
    let painter = ui.painter();
    painter.circle(middle, COMPASS / 2.0, colors.surface, Stroke::new(1.0_f32, if response.hovered() { colors.accent } else { colors.line }));
    let north = Vec2::angled(-heading - std::f32::consts::FRAC_PI_2);
    let aside = north.rot90();
    let tip = |way: f32| return along(middle, north, way * 13.0);
    for (way, color) in [(1.0, NORTH), (-1.0, colors.muted)]
    {
        painter.add(egui::Shape::convex_polygon(vec![tip(way), along(middle, aside, 4.5), along(middle, aside, -4.5)], color, Stroke::NONE));
    }
    painter.text(along(middle, north, 17.5), Align2::CENTER_CENTER, "N", theme::strong_font(ui.style(), 8.5), colors.text);
    if response.on_hover_cursor(egui::CursorIcon::PointingHand).explained(&hints::map::COMPASS).clicked()
    {
        // The nearest whole turn, or it would spin around as often as it was turned.
        let whole = (panel.flight.wanted.heading / std::f32::consts::TAU).round() * std::f32::consts::TAU;
        panel.flight.wanted.heading = whole;
    }
}

#[cfg(test)]
mod tests;
