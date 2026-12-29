//! The route on the map: the line through its stops, the numbers of the next
//! ones, and the bar that leads from stop to stop.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, pos2};
use super::MapAction;
use super::asked_leg::AskedLeg;
use super::floating_windows::ROUTE_BAR;
use super::mark_motion::drawn_part;
use super::super::cards::floating_frame;
use super::super::chips::{Chip, choice};
use super::super::compact_text::{distance_in_words, with_its_end};
use super::super::hint::{Explained, Hint};
use super::super::hints::map_lists as hints;
pub(super) use crate::capabilities::world_map::measures::travel_time_in_words as time_in_words;
use super::super::icons::{Icon, Weight, icon_button, icon_toggle, labeled_button};
use super::super::progress_marks::progress_bar;
use super::super::super::theme;
use super::super::super::window::{MapPanelState, MapRoute, RouteStop, ShownMap, ShownWay};
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::roads::{Aim, Leg};
use crate::capabilities::world_map::route::{OrderFigures, StopOrder, Travel};
use crate::capabilities::world_map::schema::RoadsSpec;

pub(in super::super) const LINE_COLOR: Color32 = Color32::from_rgb(90, 200, 250);
pub(super) const LINE_WIDTH: f32 = 2.5;
pub(super) const NEXT_WIDTH: f32 = 5.0;

/// What lies around the line, so that it is found on a light road as on a dark
/// one. It does not fade with the later legs.
pub(super) const SHADE: Color32 = Color32::from_black_alpha(170);

/// The way that lies behind: its shade, and how much is left of its colours.
const BEHIND_SHADE: Color32 = Color32::from_black_alpha(130);
const BEHIND: f32 = 0.25;

/// The legs after the next one get fainter, over so many of them.
const FADING_LEGS: usize = 10;

pub(in super::super) const NUMBER_COLOR: Color32 = Color32::from_rgb(8, 22, 34);

/// How far the bar is above the lower edge of the map.
const BAR_MARGIN: f32 = 12.0;

/// The bar is no wider than this while the map goes along with somebody who drives.
const WHILE_DRIVING: f32 = 560.0;

/// What stays free beside the bar: the zoom buttons with their margins.
const BAR_SIDE_ROOM: f32 = 56.0;

/// From this width on, the length of the route and every choice stand on one line.
const WIDE_BAR: f32 = 800.0;

/// From this width on, the buttons leave room for the name of the stop between them.
const NAME_BETWEEN: f32 = 520.0;

/// Below this width the bar says `1 of 51` and not `Stop 1 of 51`.
const WORD_FOR_STOP: f32 = 270.0;

/// A leg that takes less than this has no time beside its length.
pub(super) const TOLD_SECONDS: f64 = 10.0;

/// Letters of a name the bar shows.
const LONGEST_NAME: usize = 36;

/// The same where no district stands beside it.
const LONGEST_ALONE: usize = 56;

/// Dashes beside the roads, and the gaps between them.
const DASH: f32 = 6.0;
const DASH_GAP: f32 = 5.0;

/// How far apart the arrows on the way to the next stop are.
const ARROW_EVERY: f32 = 90.0;
const ARROW_SIDE: f32 = 5.0;
/// How wide the bar is that says how much of a shown way lies behind.
const RIDE_BAR: f32 = 90.0;

/// Draw the way that is left; the part behind the user is only hinted at.
pub(super) fn draw_route(painter: &egui::Painter, map: &ShownMap, route: &MapRoute, placed: Rect, asked: AskedLeg)
{
    for leg in route.behind()
    {
        draw_leg(painter, &points_of(map, leg, placed), leg, [LINE_COLOR, BEHIND_SHADE].map(|color| return color.gamma_multiply(BEHIND)), LINE_WIDTH);
    }
    draw_way_ahead(painter, map, route, placed, (usize::MAX, asked));
}

/// Draw the way to the next stop, with so many `legs` in all, and the one that is
/// `asked` for so that it stands out.
pub(super) fn draw_way_ahead(painter: &egui::Painter, map: &ShownMap, route: &MapRoute, placed: Rect, (legs, asked): (usize, AskedLeg))
{
    // The next leg lies over the later ones where they share a road, and the one that is
    // asked for over all of them.
    let legs = route.ahead().len().min(legs);
    let raised = asked.now().map(|(index, _)| return index).filter(|index| return *index < legs);
    let later = (0..legs).rev().filter(|index| return Some(*index) != raised);
    for index in later.chain(raised)
    {
        let Some(leg) = route.ahead().get(index) else
        {
            continue;
        };
        let points = points_of(map, leg, placed);
        let strength = asked.strength(index);
        if index > 0
        {
            let raised = asked.raised(index);
            let color = LINE_COLOR.gamma_multiply(egui::lerp(strength_of(index)..=1.0, raised) * strength);
            draw_leg(painter, &points, leg, [color, SHADE.gamma_multiply(strength)], egui::lerp(LINE_WIDTH..=NEXT_WIDTH, raised));
            if raised > 0.0
            {
                draw_arrows(painter, &points, raised);
            }
            continue;
        }
        // The way to the next stop is drawn from here to there. One that begins where the
        // player is would begin again with every step.
        let stop = route.next_stop().map_or([0.0; 2], |stop| return stop.world);
        let ends = [if route.is_led() { stop } else { route.here() }, stop];
        let part = drawn_part(painter.ctx(), egui::Id::new("map_next_leg"), ends.map(|end| return end.map(f64::to_bits)));
        let points = first_part(&points, part);
        draw_leg(painter, &points, leg, [LINE_COLOR, SHADE].map(|color| return color.gamma_multiply(strength)), NEXT_WIDTH);
        draw_arrows(painter, &points, strength);
    }
}

/// How far apart the pieces are in which the line keeps names away.
const PIECE: f32 = 8.0;

/// Where the next `legs` of the way run on the canvas, in small pieces: a name on the
/// map stands beside them where it can.
pub(super) fn along_the_route(canvas: Rect, map: &ShownMap, route: &MapRoute, placed: Rect, legs: usize) -> Vec<Rect>
{
    return route.ahead().iter().take(legs).flat_map(|leg| return pieces_of(canvas, map, leg, placed)).collect();
}

/// The same for one leg.
pub(super) fn pieces_of(canvas: Rect, map: &ShownMap, leg: &Leg, placed: Rect) -> Vec<Rect>
{
    let side = egui::Vec2::splat(PIECE);
    let near = canvas.expand(PIECE);
    let mut pieces = Vec::new();
    let points = points_of(map, leg, placed);
    for (from, to) in points.iter().zip(points.iter().skip(1))
    {
        if !near.intersects(Rect::from_two_pos(*from, *to))
        {
            continue;
        }
        // cast: allow a line on the screen has few pieces, and none has a negative number
        let count = (from.distance(*to) / PIECE).ceil().clamp(1.0, 1000.0) as u16;
        let places = (0..count).map(|piece| return from.lerp(*to, f32::from(piece) / f32::from(count)));
        pieces.extend(places.filter(|place| return near.contains(*place)).map(|place| return Rect::from_center_size(place, side)));
    }
    return pieces;
}

/// Whether any of a leg is on the canvas.
pub(super) fn is_in_sight(canvas: Rect, map: &ShownMap, leg: &Leg, placed: Rect) -> bool
{
    let points = points_of(map, leg, placed);
    return points.iter().zip(points.iter().skip(1)).any(|(from, to)| return canvas.intersects(Rect::from_two_pos(*from, *to)));
}

/// How much of the colour a leg has that is so many legs after the next one.
pub(super) fn strength_of(after: usize) -> f32
{
    // cast: allow both are small counts
    let share = after.min(FADING_LEGS) as f32 / FADING_LEGS as f32;
    return egui::lerp(0.95..=0.62, share);
}

/// The first part of a line, for one that is still being drawn.
fn first_part(points: &[Pos2], part: f32) -> Vec<Pos2>
{
    if part >= 1.0
    {
        return points.to_vec();
    }
    let pairs = || return points.iter().zip(points.iter().skip(1));
    let mut left = pairs().map(|(from, to)| return from.distance(*to)).sum::<f32>() * part;
    let mut drawn: Vec<Pos2> = points.iter().take(1).copied().collect();
    for (from, to) in pairs()
    {
        let length = from.distance(*to);
        if length >= left
        {
            drawn.push(from.lerp(*to, left / length.max(f32::EPSILON)));
            break;
        }
        drawn.push(*to);
        left -= length;
    }
    return drawn;
}

pub(super) fn points_of(map: &ShownMap, leg: &Leg, placed: Rect) -> Vec<Pos2>
{
    let places = leg.line.iter().filter_map(|world| return map.place_of(*world));
    return places.map(|point| return placed.lerp_inside(point.to_vec2())).collect();
}

/// The part on roads is a solid line, and the way to them is dashed. A way that
/// uses no road is solid as well: that is how an aircraft goes.
fn draw_leg(painter: &egui::Painter, points: &[Pos2], leg: &Leg, [color, shade]: [Color32; 2], width: f32)
{
    let shade = Stroke::new(width + 2.0, shade);
    let [from, to] = leg.on_road;
    if from >= to
    {
        painter.add(egui::Shape::line(points.to_vec(), shade));
        painter.add(egui::Shape::line(points.to_vec(), Stroke::new(width, color)));
        return;
    }
    // A line that is still being drawn has only its first points.
    let road = points.get(from..to.min(points.len())).unwrap_or_default().to_vec();
    painter.add(egui::Shape::line(road.clone(), shade));
    painter.add(egui::Shape::line(road, Stroke::new(width, color)));
    let ends = [points.get(..from.saturating_add(1).min(points.len())), points.get(to.saturating_sub(1)..)];
    for beside in ends.into_iter().flatten()
    {
        for stroke in [shade, Stroke::new(width, color)]
        {
            painter.extend(egui::Shape::dashed_line(beside, stroke, DASH, DASH_GAP));
        }
    }
}

/// Small arrows that say which way to go.
pub(super) fn draw_arrows(painter: &egui::Painter, points: &[Pos2], strength: f32)
{
    let stroke = Stroke::new(2.0_f32, NUMBER_COLOR.gamma_multiply(strength));
    let mut walked = ARROW_EVERY / 2.0;
    for (from, to) in points.iter().zip(points.iter().skip(1))
    {
        let length = from.distance(*to);
        while walked < length
        {
            let share = walked / length;
            let ahead = pos2((to.x - from.x) / length * ARROW_SIDE, (to.y - from.y) / length * ARROW_SIDE);
            let middle = from.lerp(*to, share);
            let tip = pos2(middle.x + ahead.x, middle.y + ahead.y);
            let wing = |side: f32| return pos2(middle.x - ahead.x - ahead.y * side, middle.y - ahead.y + ahead.x * side);
            if painter.clip_rect().contains(middle)
            {
                painter.add(egui::Shape::line(vec![wing(0.9), tip, wing(-0.9)], stroke));
            }
            walked += ARROW_EVERY;
        }
        walked -= length;
    }
}

/// How much the bar has on a line, and between which edges it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
enum BarLayout
{
    /// The next stop, and under it how all of the route is travelled.
    Whole,
    /// The next stop alone.
    OneLine,
    /// The name of the next stop under the buttons.
    NameBelow,
}

impl BarLayout
{
    /// The layout on a map as wide as `canvas`, and the part of its width that the bar can
    /// take. The zoom buttons stand in the right corner. As much stays free on the left,
    /// until the bar needs that room itself.
    fn on(canvas: Rect) -> (Self, egui::Rangef)
    {
        let centered = canvas.x_range().shrink(BAR_SIDE_ROOM);
        if centered.span() >= NAME_BETWEEN
        {
            return (if centered.span() >= WIDE_BAR { Self::Whole } else { Self::OneLine }, centered);
        }
        let all = egui::Rangef::new(canvas.left() + BAR_MARGIN, centered.max);
        return (if all.span() >= NAME_BETWEEN { Self::OneLine } else { Self::NameBelow }, all);
    }
}

/// Where the user is on the route, over the lower edge of the map: the next
/// stop, how far it is, how the route is travelled, and the button that takes
/// the route off the map.
pub(super) fn route_bar(ui: &egui::Ui, canvas: Rect, panel: &MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let route = panel.route.as_ref()?;
    let mut action = None;
    let (layout, room) = BarLayout::on(canvas);
    // Whoever drives needs the next stop alone, and the way ahead free.
    let is_driving = panel.live.is_followed;
    let layout = if is_driving && layout == BarLayout::Whole { BarLayout::OneLine } else { layout };
    let middle = pos2(room.center(), canvas.bottom() - BAR_MARGIN);
    egui::Area::new(egui::Id::new(ROUTE_BAR)).pivot(Align2::CENTER_BOTTOM).fixed_pos(middle).show(ui.ctx(), |ui| {
        ui.set_max_width(if is_driving { room.span().min(WHILE_DRIVING) } else { room.span() });
        floating_frame(ui).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
            // A narrow map gets the stop alone, and how to travel on demand: the
            // bar would lie on the way it shows.
            let is_wide = layout == BarLayout::Whole;
            let open_id = egui::Id::new(ROUTE_BAR).with("choices");
            let mut is_open = ui.data(|data| return data.get_temp::<bool>(open_id)).unwrap_or_default();
            let next = route.next_stop();
            if is_wide || next.is_none()
            {
                ui.horizontal_wrapped(|ui| {
                    match next
                    {
                        Some(stop) => action = stop_controls(ui, map, route, stop),
                        None =>
                        {
                            let (words, hint) = match route.closed_off()
                            {
                                0 => ("Nothing on this route is missing in this save.", &hints::ROUTE_DONE),
                                _ => ("What is left of this route lies where the police hunts you now.", &hints::ROUTE_CLOSED),
                            };
                            ui.label(words).explained(hint);
                        }
                    }
                    action = bar_buttons(ui, (is_wide, panel.can_ride_along()), open_id, &mut is_open).or(action.take());
                });
            }
            else if let Some(stop) = next
            {
                let at_the_end = egui::Layout::right_to_left(egui::Align::Center);
                ui.horizontal(|ui| {
                    ui.set_width(ui.available_width());
                    action = match &panel.shown_way
                    {
                        Some(way) => ride_buttons(ui, way),
                        None => step_controls(ui, map, route),
                    };
                    ui.with_layout(at_the_end, |ui| {
                        action = match &panel.shown_way
                        {
                            Some(_) => icon_button(ui, Icon::Close, &hints::END_RIDE).clicked().then_some(MapAction::EndRide),
                            None => bar_buttons(ui, (is_wide, panel.can_ride_along()), open_id, &mut is_open),
                        }.or(action.take());
                        if layout == BarLayout::OneLine
                        {
                            action = way_and_name(ui, map, panel, stop).or(action.take());
                        }
                    });
                });
                if layout == BarLayout::NameBelow
                {
                    let line = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
                    let below = ui.allocate_ui_with_layout(line, at_the_end, |ui| return way_and_name(ui, map, panel, stop));
                    action = below.inner.or(action.take());
                }
            }
            if is_wide
            {
                ui.horizontal_wrapped(|ui| {
                    whole_way(ui, map, route);
                    if map.model.has_roads()
                    {
                        ui.separator();
                        action = travel_buttons(ui, map, route).or(action.take());
                    }
                    if !route.orders().is_empty()
                    {
                        ui.separator();
                        action = order_buttons(ui, map, route).or(action.take());
                    }
                });
            }
            else if is_open
            {
                // Each choice on a line of its own, so that none is torn in two.
                ui.horizontal_wrapped(|ui| whole_way(ui, map, route));
                ui.horizontal_wrapped(|ui| action = travel_buttons(ui, map, route).or(action.take()));
                ui.horizontal_wrapped(|ui| action = order_buttons(ui, map, route).or(action.take()));
            }
        });
    });
    return action;
}

/// The end of a line, from its right edge: the button that leaves the stop out, how far it
/// is, and its name in what is left.
fn way_and_name(ui: &mut egui::Ui, map: &ShownMap, panel: &MapPanelState, stop: &RouteStop) -> Option<MapAction>
{
    let route = panel.route.as_ref()?;
    // Whoever is only shown the way leaves nothing out of it.
    let action = if panel.shown_way.is_some() { None } else { skip_button(ui, route) };
    way_to_next(ui, map, route);
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        if let Some(marker) = marker_of(map, stop)
        {
            let name = egui::Label::new(theme::strong(ui, &marker.item_name, theme::BODY_SIZE)).truncate();
            ui.add(name).explained(hints::NEXT_STOP.named(&marker.item_name));
        }
    });
    return action;
}

/// The buttons at the end of the bar: how to travel, where that is not on a line
/// of its own, and the one that takes the route away.
fn bar_buttons(ui: &mut egui::Ui, (is_wide, can_ride): (bool, bool), open_id: egui::Id, is_open: &mut bool) -> Option<MapAction>
{
    // The words stand on the button beside the filters. A bin here would seem to be for the
    // stop that the bar names.
    let remove = |ui: &mut egui::Ui| return icon_button(ui, Icon::Close, &hints::REMOVE_ROUTE).clicked().then_some(MapAction::EndRoute);
    let ride = |ui: &mut egui::Ui| return can_ride && icon_button(ui, Icon::Play, &hints::RIDE_ALONG).clicked();
    if is_wide
    {
        let is_ride = can_ride && labeled_button(ui, Icon::Play, hints::RIDE_ALONG.name, Weight::Plain).explained(&hints::RIDE_ALONG).clicked();
        return remove(ui).or(is_ride.then_some(MapAction::RideAlong));
    }
    // From right to left, the last one comes first.
    let action = remove(ui);
    let action = if ride(ui) { Some(MapAction::RideAlong) } else { action };
    if icon_toggle(ui, Icon::Sliders, &hints::HOW_TRAVELLED, *is_open).clicked()
    {
        *is_open = !*is_open;
        ui.data_mut(|data| data.insert_temp(open_id, *is_open));
    }
    return action;
}

/// While somebody is shown the way: stand still or go on, go faster, and how much of the way
/// lies behind.
fn ride_buttons(ui: &mut egui::Ui, way: &ShownWay) -> Option<MapAction>
{
    let mut action = None;
    let hold = if way.ride.is_held { Icon::Play } else { Icon::Pause };
    if icon_button(ui, hold, &hints::HOLD_RIDE).clicked()
    {
        action = Some(MapAction::HoldRide);
    }
    if icon_toggle(ui, Icon::Forward, &hints::HURRY_RIDE, way.ride.is_hurried).clicked()
    {
        action = Some(MapAction::HurryRide);
    }
    progress_bar(ui, RIDE_BAR, way.ride.share()).explained(&hints::RIDE_ALONG);
    return action;
}

/// How long all of the way ahead is.
fn whole_way(ui: &mut egui::Ui, map: &ShownMap, route: &MapRoute)
{
    let sign = Icon::Route.show(ui, 15.0, LINE_COLOR);
    let left = route.stops().len().saturating_sub(route.next_index());
    match way_left(map, route)
    {
        Some(way) => sign.union(ui.label(theme::muted(ui, way))).explained(hints::WAY_LEFT.now(how_long(map, route.travel()))),
        None => sign.union(ui.label(theme::muted(ui, format!("{left} left")))).explained(&hints::STOPS_COUNT),
    };
}

/// `46.4 km, about 42 min`.
pub(super) fn way_in_words(map: &ShownMap, way: (f64, Option<f64>)) -> Option<String>
{
    return way_told(map, way, ["", ""]);
}

/// All that is ahead of a route: `84.6 km, about 1 h 51 min of driving`. What is to be done
/// at the stops takes time as well, so it says what the time is for.
pub(in super::super) fn way_left(map: &ShownMap, route: &MapRoute) -> Option<String>
{
    let (by, doing) = if route.travel() == Travel::Air { (" by air", " of flying") } else { ("", " of driving") };
    return way_told(map, route.left(), [by, doing]);
}

/// The same for a line with other words on it: `14.0 km, 14 min driving`.
pub(in super::super) fn way_in_brief(map: &ShownMap, route: &MapRoute) -> Option<String>
{
    let (length, seconds) = route.left();
    let doing = if route.travel() == Travel::Air { "flying" } else { "driving" };
    let time = seconds.map_or_else(String::new, |seconds| return format!(", {} {doing}", time_in_words(seconds)));
    return length_in_words(map, length).map(|length| return format!("{length}{time}"));
}

fn way_told(map: &ShownMap, (length, seconds): (f64, Option<f64>), [by, doing]: [&str; 2]) -> Option<String>
{
    let time = seconds.map_or_else(String::new, |seconds| return format!(", about {}{doing}", time_in_words(seconds)));
    return length_in_words(map, length).map(|length| return format!("{length}{by}{time}"));
}

fn travel_buttons(ui: &mut egui::Ui, map: &ShownMap, route: &MapRoute) -> Option<MapAction>
{
    return travel_choice(ui, map, route.travel()).map(|travel| return MapAction::TravelBy(travel, route.order()));
}

fn order_buttons(ui: &mut egui::Ui, map: &ShownMap, route: &MapRoute) -> Option<MapAction>
{
    if route.orders().is_empty()
    {
        return None;
    }
    return order_choice(ui, map, route.order(), route.orders()).map(|order| return MapAction::TravelBy(route.travel(), order));
}

/// What the time of a way is reckoned from.
pub(super) fn how_long(map: &ShownMap, travel: Travel) -> String
{
    let routes = &map.model.layout.routes;
    let kilometres = |speed: f64| return format!("{:.0} km/h", speed * 3.6);
    return match (travel, &routes.roads)
    {
        (Travel::Road(_), Some(RoadsSpec { speeds, .. })) => format!(
            "Reckoned with {} on highways, {} on streets, {} on narrow roads and {} beside them.",
            kilometres(speeds.highway),
            kilometres(speeds.street),
            kilometres(speeds.lane),
            kilometres(speeds.off_road),
        ),
        _ => routes.air_speed.map_or_else(
            || return "In straight lines from stop to stop.".to_string(),
            |speed| return format!("In straight lines from stop to stop, at {}.", kilometres(speed)),
        ),
    };
}

/// By land or by air, and by land the fastest or the shortest way. Returns what
/// was chosen anew.
pub(super) fn travel_choice(ui: &mut egui::Ui, map: &ShownMap, travel: Travel) -> Option<Travel>
{
    if !map.model.has_roads()
    {
        return None;
    }
    let mut chosen = travel;
    ui.spacing_mut().item_spacing.x = 4.0;
    let aim = if let Travel::Road(aim) = travel { aim } else { Aim::default() };
    let is_by_road = matches!(travel, Travel::Road(_));
    if Chip::new("By land", is_by_road).show(ui).explained(&hints::BY_LAND).clicked()
    {
        chosen = Travel::Road(aim);
    }
    if Chip::new("By air", !is_by_road).show(ui).explained(&hints::BY_AIR).clicked()
    {
        chosen = Travel::Air;
    }
    if is_by_road
    {
        ui.separator();
        choice(ui, &mut chosen, Travel::Road(Aim::Fastest), "Fastest", None).explained(&hints::FASTEST);
        choice(ui, &mut chosen, Travel::Road(Aim::Shortest), "Shortest", None).explained(&hints::SHORTEST);
    }
    return (chosen != travel).then_some(chosen);
}

/// Which stop comes after which. With a planned route each order has its time
/// behind its name. Returns what was chosen anew.
pub(super) fn order_choice(ui: &mut egui::Ui, map: &ShownMap, order: StopOrder, figures: &[OrderFigures]) -> Option<StopOrder>
{
    let mut chosen = None;
    ui.spacing_mut().item_spacing.x = 4.0;
    for (own, hint) in [(StopOrder::Mixed, &hints::MIXED_ORDER), (StopOrder::KindByKind, &hints::KIND_BY_KIND)]
    {
        let figures = figures.iter().find(|figures| return figures.order == own);
        let mut chip = Chip::new(hint.name, order == own);
        if let Some(OrderFigures { length, seconds, .. }) = figures
        {
            let count = seconds.map(time_in_words).or_else(|| return length_in_words(map, *length));
            chip = if let Some(count) = count { chip.count(count) } else { chip };
        }
        let now = figures.map_or_else(String::new, |figures| return order_in_words(map, figures));
        if chip.show(ui).explained(hint.now(now)).clicked() && order != own
        {
            chosen = Some(own);
        }
    }
    return chosen;
}

/// `47.7 km, about 1 h 11 min, 38 changes of activity`.
fn order_in_words(map: &ShownMap, figures: &OrderFigures) -> String
{
    let way = way_in_words(map, (figures.length, figures.seconds)).map_or_else(String::new, |way| return format!("{way}, "));
    return format!("{way}{}", figures.changes_in_words());
}

fn marker_of<'m>(map: &'m ShownMap, stop: &RouteStop) -> Option<&'m MapMarker>
{
    return stop.missing.first().and_then(|key| return map.stop_marker(key));
}

/// The next stop, and the ways on from it.
fn stop_controls(ui: &mut egui::Ui, map: &ShownMap, route: &MapRoute, stop: &RouteStop) -> Option<MapAction>
{
    let action = step_controls(ui, map, route);
    if let Some(marker) = marker_of(map, stop)
    {
        // A name that has the district in it says it already.
        let area = marker.area.as_deref().filter(|area| return !marker.item_name.contains(area));
        let longest = if area.is_some() { LONGEST_NAME } else { LONGEST_ALONE };
        ui.label(theme::strong(ui, shortened(&marker.item_name, longest), theme::BODY_SIZE)).explained(hints::NEXT_STOP.named(&marker.item_name));
        if stop.missing.len() > 1
        {
            ui.label(format!("and {} more", stop.missing.len().saturating_sub(1))).explained(&hints::MORE_AT_STOP);
        }
        if let Some(area) = area
        {
            ui.weak(shortened(area, LONGEST_NAME)).explained(hints::STOP_DISTRICT.named(area));
        }
    }
    if route.next_leg().is_some_and(|leg| return length_in_words(map, leg.length).is_some())
    {
        ui.separator();
    }
    way_to_next(ui, map, route);
    return skip_button(ui, route).or(action);
}

/// To the stop before, to the one after, and between them which one this is.
fn step_controls(ui: &mut egui::Ui, map: &ShownMap, route: &MapRoute) -> Option<MapAction>
{
    let mut action = None;
    let word = if ui.available_width() < WORD_FOR_STOP { "" } else { "Stop " };
    if step_button(ui, route.can_step(false), Icon::ChevronLeft, (&hints::STOP_BEFORE, "Nothing is left to do at a stop before this one."))
    {
        action = Some(MapAction::StepRoute(false));
    }
    let text = format!("{word}{} of {}", route.next_index().saturating_add(1), route.stops().len());
    let left = way_left(map, route).map_or_else(String::new, |way| return format!("{way} until the last stop"));
    if ui.button(text).explained(hints::SHOW_STOP.now(left)).clicked()
    {
        action = Some(MapAction::ShowStop);
    }
    if step_button(ui, route.can_step(true), Icon::ChevronRight, (&hints::STOP_AFTER, "This is the last stop with something left to do."))
    {
        action = Some(MapAction::StepRoute(true));
    }
    return action;
}

/// How far the next stop is: `1.2 km  3 min`.
fn way_to_next(ui: &mut egui::Ui, map: &ShownMap, route: &MapRoute)
{
    let Some((leg, length)) = route.next_leg().and_then(|leg| return Some((leg, length_in_words(map, leg.length)?))) else
    {
        return;
    };
    let mut words = egui::text::LayoutJob::default();
    // In a line that may wrap, words stand at its foot unless they say otherwise.
    let plain = egui::TextFormat { font_id: egui::FontId::proportional(theme::BODY_SIZE), valign: egui::Align::Center, ..Default::default() };
    words.append(&length, 0.0, egui::TextFormat { color: theme::colors(ui).text, ..plain.clone() });
    if let Some(seconds) = leg.seconds.filter(|seconds| return *seconds >= TOLD_SECONDS)
    {
        words.append(&time_in_words(seconds), 8.0, egui::TextFormat { color: theme::colors(ui).muted, ..plain });
    }
    ui.label(words).explained(&hints::WAY_TO_NEXT);
}

fn skip_button(ui: &mut egui::Ui, route: &MapRoute) -> Option<MapAction>
{
    let is_clicked = ui.button("Skip").explained(hints::SKIP.named("Skip")).clicked();
    return is_clicked.then(|| return MapAction::LeaveOut(route.next_index()));
}

/// A length as people say it, where the package knows that it is in metres.
pub(super) fn length_in_words(map: &ShownMap, length: f64) -> Option<String>
{
    return distance_in_words(length, map.model.layout.routes.is_in_metres);
}

/// How far a marker is from where the player saved.
pub(super) fn way_to(map: &ShownMap, marker: &MapMarker) -> Option<String>
{
    return map.distance(marker).and_then(|distance| return length_in_words(map, distance));
}

fn step_button(ui: &mut egui::Ui, can_step: bool, icon: Icon, (hint, why_not): (&'static Hint, &str)) -> bool
{
    let refused = if can_step { "" } else { why_not };
    return ui.add_enabled_ui(can_step, |ui| return icon_button(ui, icon, hint.refused(refused)).clicked()).inner;
}

/// A long name without its middle, where its end tells it from others, or else its start.
fn shortened(name: &str, longest: usize) -> String
{
    let is_short = |text: &str| return text.chars().count() <= longest;
    let kept = with_its_end(name, is_short);
    if is_short(&kept)
    {
        return kept;
    }
    let start: String = name.chars().take(longest).collect();
    return format!("{}\u{2026}", start.trim_end());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;

    #[test]
    fn on_a_narrow_map_the_name_of_a_stop_goes_under_the_buttons()
    {
        let on = |width: f32| return BarLayout::on(Rect::from_min_size(pos2(100.0, 0.0), egui::vec2(width, 400.0)));
        assert_eq!(on(1000.0), (BarLayout::Whole, egui::Rangef::new(156.0, 1044.0)));
        assert_eq!(on(700.0), (BarLayout::OneLine, egui::Rangef::new(156.0, 744.0)));
        assert_eq!(on(600.0), (BarLayout::OneLine, egui::Rangef::new(112.0, 644.0)));
        assert_eq!(on(366.0), (BarLayout::NameBelow, egui::Rangef::new(112.0, 410.0)));
    }

    #[test]
    fn a_long_name_keeps_what_tells_it_from_others()
    {
        assert_eq!(shortened("Mulholland Intersection (stunt jump 59)", 56), "Mulholland Intersection (stunt jump 59)");
        assert_eq!(shortened("Mulholland Intersection (stunt jump 59)", 30), "Mulholland In\u{2026} (stunt jump 59)");
        assert_eq!(shortened("A name without an end of its own", 12), "A name witho\u{2026}");
    }

    #[test]
    fn a_line_is_drawn_from_its_start_and_what_comes_later_is_fainter()
    {
        let line = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 30.0)];
        assert_eq!(first_part(&line, 1.0), line);
        assert_eq!(first_part(&line, 0.5), [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0)]);
        assert_eq!(first_part(&line, 0.0), [pos2(0.0, 0.0), pos2(0.0, 0.0)]);
        assert!(strength_of(1) > strength_of(5) && strength_of(5) > strength_of(10));
        assert_eq!(strength_of(10).to_bits(), strength_of(58).to_bits());
    }

    #[test]
    fn lengths_are_told_only_where_the_package_knows_their_unit()
    {
        let mut map = sample_map();
        assert_eq!(length_in_words(&map, 1234.0), None);
        assert_eq!(way_in_words(&map, (1234.0, None)), None);
        map.model.layout.routes.is_in_metres = true;
        let words = [4.0, 432.0, 1234.0].map(|length| return length_in_words(&map, length).unwrap_or_default());
        assert_eq!(words, ["4 m", "430 m", "1.2 km"]);
    }
}
