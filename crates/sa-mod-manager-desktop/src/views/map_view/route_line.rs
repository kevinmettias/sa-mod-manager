//! The route on the map: the line through its stops, the numbers of the next
//! ones, and the bar that leads from stop to stop.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, pos2, vec2};
use super::MapAction;
use super::floating_windows::ROUTE_BAR;
use super::mark_motion::drawn_part;
use super::super::cards::floating_frame;
use super::super::chips::{Chip, choice};
use super::super::compact_text::distance_in_words;
use super::super::icons::{Icon, Weight, icon_button, icon_toggle, labeled_button};
use super::super::super::theme;
use super::super::super::window::{MapPanelState, MapRoute, RouteStop, ShownMap};
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::roads::{Aim, Leg};
use crate::capabilities::world_map::route::{OrderFigures, StopOrder, Travel};
use crate::capabilities::world_map::schema::RoadsSpec;

pub(super) const LINE_COLOR: Color32 = Color32::from_rgb(90, 200, 250);
const LINE_WIDTH: f32 = 2.5;
const NEXT_WIDTH: f32 = 5.0;

/// The legs after the next one get fainter, over so many of them.
const FADING_LEGS: usize = 10;

/// How many of the next stops have their number on the map.
const NUMBERED_STOPS: usize = 9;

const NUMBER_SIZE: f32 = 11.5;
pub(super) const NUMBER_COLOR: Color32 = Color32::from_rgb(8, 22, 34);

/// How far the bar is above the lower edge of the map.
const BAR_MARGIN: f32 = 12.0;

/// What stays free beside the bar: the zoom buttons with their margins.
const BAR_SIDE_ROOM: f32 = 56.0;

/// From this width on, the length of the route and every choice stand on one line.
const WIDE_BAR: f32 = 745.0;

/// Letters of a name the bar shows.
const LONGEST_NAME: usize = 36;

/// Dashes beside the roads, and the gaps between them.
const DASH: f32 = 6.0;
const DASH_GAP: f32 = 5.0;

/// How far apart the arrows on the way to the next stop are.
const ARROW_EVERY: f32 = 90.0;
const ARROW_SIDE: f32 = 5.0;

/// Draw the way that is left; the part behind the user is only hinted at.
pub(super) fn draw_route(painter: &egui::Painter, map: &ShownMap, route: &MapRoute, placed: Rect)
{
    for leg in route.behind()
    {
        draw_leg(painter, &points_of(map, leg, placed), leg, LINE_WIDTH, LINE_COLOR.gamma_multiply(0.25));
    }
    // The next leg lies over the later ones where they share a road.
    for (index, leg) in route.ahead().iter().enumerate().rev()
    {
        let points = points_of(map, leg, placed);
        if index > 0
        {
            draw_leg(painter, &points, leg, LINE_WIDTH, LINE_COLOR.gamma_multiply(strength_of(index)));
            continue;
        }
        // The way to the next stop is drawn from here to there.
        let ends = [route.here(), route.next_stop().map_or([0.0; 2], |stop| return stop.world)];
        let part = drawn_part(painter.ctx(), egui::Id::new("map_next_leg"), ends.map(|end| return end.map(f64::to_bits)));
        let points = first_part(&points, part);
        draw_leg(painter, &points, leg, NEXT_WIDTH, LINE_COLOR);
        draw_arrows(painter, &points);
    }
}

/// How much of the colour a leg has that is so many legs after the next one.
fn strength_of(after: usize) -> f32
{
    // cast: allow both are small counts
    let share = after.min(FADING_LEGS) as f32 / FADING_LEGS as f32;
    return egui::lerp(0.9..=0.38, share);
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

fn points_of(map: &ShownMap, leg: &Leg, placed: Rect) -> Vec<Pos2>
{
    let places = leg.line.iter().filter_map(|world| return map.place_of(*world));
    return places.map(|point| return placed.lerp_inside(point.to_vec2())).collect();
}

/// The part on roads is a solid line, and the way to them is dashed. A way that
/// uses no road is solid as well: that is how an aircraft goes.
fn draw_leg(painter: &egui::Painter, points: &[Pos2], leg: &Leg, width: f32, color: Color32)
{
    let strength = f32::from(color.a()) / 255.0;
    let shade = Stroke::new(width + 2.0, Color32::from_black_alpha(130).gamma_multiply(strength));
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
        painter.extend(egui::Shape::dashed_line(beside, Stroke::new(width, color), DASH, DASH_GAP));
    }
}

/// Small arrows that say which way to go.
fn draw_arrows(painter: &egui::Painter, points: &[Pos2])
{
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
                painter.add(egui::Shape::line(vec![wing(0.9), tip, wing(-0.9)], Stroke::new(2.0_f32, NUMBER_COLOR)));
            }
            walked += ARROW_EVERY;
        }
        walked -= length;
    }
}

/// The numbers lie over the markers, so they are drawn after them.
pub(super) fn draw_stop_numbers(painter: &egui::Painter, map: &ShownMap, route: &MapRoute, placed: Rect, radius: f32)
{
    for (index, stop) in route.way_ahead().take(NUMBERED_STOPS)
    {
        let Some(point) = map.place_of(stop.world).map(|point| return placed.lerp_inside(point.to_vec2())) else
        {
            continue;
        };
        let number = index.saturating_add(1).to_string();
        let font = theme::strong_font(&painter.ctx().style(), NUMBER_SIZE);
        let galley = painter.layout_no_wrap(number, font, NUMBER_COLOR);
        let plate = Rect::from_center_size(pos2(point.x - radius * 0.9, point.y + radius * 0.9), vec2(18.0, 18.0));
        painter.rect(plate, 9.0, LINE_COLOR, Stroke::new(1.5_f32, NUMBER_COLOR), egui::StrokeKind::Outside);
        let middle = Align2::CENTER_CENTER.anchor_size(plate.center(), galley.size());
        painter.galley(middle.min, galley, NUMBER_COLOR);
    }
}

/// Where the user is on the route, over the lower edge of the map: the next
/// stop, how far it is, how the route is travelled, and the button that takes
/// the route off the map.
pub(super) fn route_bar(ui: &egui::Ui, canvas: Rect, panel: &MapPanelState, map: &ShownMap) -> Option<MapAction>
{
    let route = panel.route.as_ref()?;
    let mut action = None;
    let middle = pos2(canvas.center().x, canvas.bottom() - BAR_MARGIN);
    // The zoom buttons stand in the corner; as much stays free on the left.
    let width = canvas.width() - 2.0 * BAR_SIDE_ROOM;
    egui::Area::new(egui::Id::new(ROUTE_BAR)).pivot(Align2::CENTER_BOTTOM).fixed_pos(middle).show(ui.ctx(), |ui| {
        ui.set_max_width(width);
        floating_frame(ui).inner_margin(egui::Margin::symmetric(12, 9)).show(ui, |ui| {
            // A narrow map gets the stop alone, and how to travel on demand: the
            // bar would lie on the way it shows.
            let is_wide = width >= WIDE_BAR;
            let open_id = egui::Id::new(ROUTE_BAR).with("choices");
            let mut is_open = ui.data(|data| return data.get_temp::<bool>(open_id)).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                match route.next_stop()
                {
                    Some(stop) => action = stop_controls(ui, map, route, stop, is_wide),
                    None =>
                    {
                        ui.label(match route.closed_off()
                        {
                            0 => "Nothing on this route is missing in this save.",
                            _ => "What is left of this route lies where the police hunts you now.",
                        });
                    }
                }
                if is_wide
                {
                    action = remove_button(ui).or(action.take());
                    return;
                }
                if icon_toggle(ui, Icon::Sliders, "How the route is travelled", is_open).clicked()
                {
                    is_open = !is_open;
                    ui.data_mut(|data| data.insert_temp(open_id, is_open));
                }
                if icon_button(ui, Icon::Remove, "Remove route").clicked()
                {
                    action = Some(MapAction::EndRoute);
                }
            });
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

fn remove_button(ui: &mut egui::Ui) -> Option<MapAction>
{
    let button = labeled_button(ui, Icon::Remove, "Remove route", Weight::Plain).on_hover_text("Take the lines off the map");
    return button.clicked().then_some(MapAction::EndRoute);
}

/// How long all of the way ahead is.
fn whole_way(ui: &mut egui::Ui, map: &ShownMap, route: &MapRoute)
{
    Icon::Route.show(ui, 15.0, LINE_COLOR);
    let left = route.stops().len().saturating_sub(route.next_index());
    let all = way_in_words(map, route.left()).map_or_else(|| return format!("{left} left"), |way| return format!("{way} in all"));
    ui.label(theme::muted(ui, all)).on_hover_text(how_long(map, route.travel()));
}

/// `46.4 km, about 42 min`.
pub(super) fn way_in_words(map: &ShownMap, (length, seconds): (f64, Option<f64>)) -> Option<String>
{
    let time = seconds.map_or_else(String::new, |seconds| return format!(", about {}", time_in_words(seconds)));
    return length_in_words(map, length).map(|length| return format!("{length}{time}"));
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
fn how_long(map: &ShownMap, travel: Travel) -> String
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
    if Chip::new("By land", is_by_road).show(ui).on_hover_text("Over the roads, in a car or on a bike").clicked()
    {
        chosen = Travel::Road(aim);
    }
    if Chip::new("By air", !is_by_road).show(ui).on_hover_text("In straight lines, in a plane or a helicopter").clicked()
    {
        chosen = Travel::Air;
    }
    if is_by_road
    {
        ui.separator();
        choice(ui, &mut chosen, Travel::Road(Aim::Fastest), "Fastest", None)
            .on_hover_text("The least time: it takes the highways even when they are a detour");
        choice(ui, &mut chosen, Travel::Road(Aim::Shortest), "Shortest", None)
            .on_hover_text("The fewest metres: it takes the small roads through towns");
    }
    return (chosen != travel).then_some(chosen);
}

/// Which stop comes after which. With a planned route each order has its time
/// behind its name. Returns what was chosen anew.
pub(super) fn order_choice(ui: &mut egui::Ui, map: &ShownMap, order: StopOrder, figures: &[OrderFigures]) -> Option<StopOrder>
{
    let mut chosen = None;
    ui.spacing_mut().item_spacing.x = 4.0;
    for (own, name, hint) in [
        (StopOrder::Mixed, "Mixed", "The least travel: whatever lies next to each other is done together."),
        (StopOrder::KindByKind, "One kind at a time", "All of one category, then all of the next: more travel, and you stay with one activity."),
    ]
    {
        let figures = figures.iter().find(|figures| return figures.order == own);
        let mut chip = Chip::new(name, order == own);
        if let Some(OrderFigures { length, seconds, .. }) = figures
        {
            let count = seconds.map(time_in_words).or_else(|| return length_in_words(map, *length));
            chip = if let Some(count) = count { chip.count(count) } else { chip };
        }
        let response = chip.show(ui).on_hover_ui(|ui| {
            ui.label(hint);
            if let Some(figures) = figures
            {
                ui.label(theme::muted(ui, order_in_words(map, figures)));
            }
        });
        if response.clicked() && order != own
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

/// The next stop, and the ways on from it. The district only where there is room.
fn stop_controls(ui: &mut egui::Ui, map: &ShownMap, route: &MapRoute, stop: &RouteStop, is_wide: bool) -> Option<MapAction>
{
    let mut action = None;
    let number = route.next_index().saturating_add(1);
    if step_button(ui, route.can_step(false), Icon::ChevronLeft, "The stop before (P)")
    {
        action = Some(MapAction::StepRoute(false));
    }
    let text = format!("Stop {number} of {}", route.stops().len());
    let all = way_in_words(map, route.left()).map_or_else(String::new, |way| return format!(". {way} in all"));
    if ui.button(text).on_hover_text(format!("Show this stop{all}")).clicked()
    {
        action = Some(MapAction::ShowStop);
    }
    if step_button(ui, route.can_step(true), Icon::ChevronRight, "The stop after (N)")
    {
        action = Some(MapAction::StepRoute(true));
    }
    let marker = stop.missing.first().and_then(|key| return map.marker(key));
    if let Some(marker) = marker
    {
        ui.label(theme::strong(ui, shortened(&marker.item_name), theme::BODY_SIZE)).on_hover_text(&marker.item_name);
        if stop.missing.len() > 1
        {
            ui.label(format!("and {} more", stop.missing.len().saturating_sub(1)));
        }
        if let Some(area) = marker.area.as_ref().filter(|_| return is_wide)
        {
            ui.weak(shortened(area));
        }
    }
    if let Some((leg, length)) = route.next_leg().and_then(|leg| return Some((leg, length_in_words(map, leg.length)?)))
    {
        ui.separator();
        ui.label(length);
        if let Some(seconds) = leg.seconds
        {
            ui.label(theme::muted(ui, time_in_words(seconds)));
        }
    }
    if ui.button("Skip").on_hover_text("Leave this stop out").clicked()
    {
        action = Some(MapAction::LeaveOut(route.next_index()));
    }
    return action;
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

/// `45 s`, `12 min` or `1 h 5 min`.
pub(super) fn time_in_words(seconds: f64) -> String
{
    if seconds < 59.5
    {
        return format!("{seconds:.0} s");
    }
    let minutes = (seconds / 60.0).round();
    let hours = (minutes / 60.0).floor();
    let rest = minutes - hours * 60.0;
    return if hours < 1.0 { format!("{minutes:.0} min") } else { format!("{hours:.0} h {rest:.0} min") };
}

fn step_button(ui: &mut egui::Ui, can_step: bool, icon: Icon, hint: &str) -> bool
{
    return ui.add_enabled_ui(can_step, |ui| return icon_button(ui, icon, hint).clicked()).inner;
}

/// The start of a long name.
fn shortened(name: &str) -> String
{
    if name.chars().count() <= LONGEST_NAME
    {
        return name.to_string();
    }
    let start: String = name.chars().take(LONGEST_NAME).collect();
    return format!("{}\u{2026}", start.trim_end());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;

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
    fn times_are_told_as_people_say_them()
    {
        assert_eq!([12.0, 59.6, 754.0, 3900.0].map(time_in_words), ["12 s", "1 min", "13 min", "1 h 5 min"]);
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
