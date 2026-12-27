//! The route on the map: the line through its stops, the numbers of the next
//! ones, and the bar that leads from stop to stop.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, pos2, vec2};
use super::MapAction;
use super::super::super::san_andreas_mod_ui::{MapRoute, RouteStop, ShownMap};

const LINE_COLOR: Color32 = Color32::from_rgb(90, 200, 250);
const LINE_WIDTH: f32 = 2.5;

/// How many of the next stops have their number on the map.
const NUMBERED_STOPS: usize = 9;

const NUMBER_SIZE: f32 = 12.0;

/// How far the bar is above the lower edge of the map.
const BAR_MARGIN: f32 = 12.0;

/// What stays free beside the bar: the zoom buttons with their margins.
const BAR_SIDE_ROOM: f32 = 56.0;

/// Letters of a name the bar shows.
const LONGEST_NAME: usize = 36;

/// Draw the way that is left; the part behind the user is only hinted at.
pub(super) fn draw_route(painter: &egui::Painter, map: &ShownMap, route: &MapRoute, placed: Rect)
{
    let on_screen = |world: [f64; 2]| -> Option<Pos2> {
        return map.place_of(world).map(|point| return placed.lerp_inside(point.to_vec2()));
    };
    let line = |from: [f64; 2], to: [f64; 2], width: f32, color: Color32| {
        if let (Some(from), Some(to)) = (on_screen(from), on_screen(to))
        {
            painter.line_segment([from, to], Stroke::new(width + 2.0, Color32::from_black_alpha(130)));
            painter.line_segment([from, to], Stroke::new(width, color));
        }
    };
    let mut before = route.start;
    for stop in route.stops().iter().take(route.next_index())
    {
        line(before, stop.world, LINE_WIDTH, LINE_COLOR.gamma_multiply(0.25));
        before = stop.world;
    }
    let mut before = route.here();
    for (index, stop) in route.way_ahead()
    {
        let width = if index == route.next_index() { LINE_WIDTH * 1.8 } else { LINE_WIDTH };
        line(before, stop.world, width, LINE_COLOR);
        before = stop.world;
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
        let galley = painter.layout_no_wrap(number, FontId::proportional(NUMBER_SIZE), Color32::BLACK);
        let corner = pos2(point.x - radius * 0.6 - galley.size().x, point.y + radius * 0.4);
        let plate = Rect::from_min_size(corner, galley.size()).expand2(vec2(4.0, 1.0));
        painter.rect(plate, 6.0, LINE_COLOR, Stroke::new(1.0_f32, Color32::BLACK), egui::StrokeKind::Outside);
        painter.galley(corner, galley, Color32::BLACK);
    }
}

/// Where the user is on the route, over the lower edge of the map.
pub(super) fn route_bar(ui: &egui::Ui, canvas: Rect, map: &ShownMap, route: &MapRoute) -> Option<MapAction>
{
    let mut action = None;
    let middle = pos2(canvas.center().x, canvas.bottom() - BAR_MARGIN);
    // The zoom buttons stand in the corner; as much stays free on the left.
    let width = canvas.width() - 2.0 * BAR_SIDE_ROOM;
    egui::Area::new(egui::Id::new("map_route_bar")).pivot(Align2::CENTER_BOTTOM).fixed_pos(middle).show(ui.ctx(), |ui| {
        ui.set_max_width(width);
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                match route.next_stop()
                {
                    Some(stop) => action = stop_controls(ui, map, route, stop),
                    None =>
                    {
                        ui.label("Nothing on this route is missing in this save.");
                    }
                }
                if ui.button("End route").clicked()
                {
                    action = Some(MapAction::EndRoute);
                }
            });
        });
    });
    return action;
}

fn stop_controls(ui: &mut egui::Ui, map: &ShownMap, route: &MapRoute, stop: &RouteStop) -> Option<MapAction>
{
    let mut action = None;
    let number = route.next_index().saturating_add(1);
    if ui.add_enabled(route.can_step(false), egui::Button::new("\u{25c0}")).on_hover_text("The stop before (P)").clicked()
    {
        action = Some(MapAction::StepRoute(false));
    }
    let text = format!("Stop {number} of {}", route.stops().len());
    if ui.button(text).on_hover_text("Show this stop").clicked()
    {
        action = Some(MapAction::ShowStop);
    }
    if ui.add_enabled(route.can_step(true), egui::Button::new("\u{25b6}")).on_hover_text("The stop after (N)").clicked()
    {
        action = Some(MapAction::StepRoute(true));
    }
    let marker = stop.missing.first().and_then(|key| {
        return map.model.markers.iter().find(|marker| return key.is(marker));
    });
    if let Some(marker) = marker
    {
        ui.strong(shortened(&marker.item_name)).on_hover_text(&marker.item_name);
        if stop.missing.len() > 1
        {
            ui.label(format!("and {} more", stop.missing.len().saturating_sub(1)));
        }
        if let Some(area) = &marker.area
        {
            ui.weak(shortened(area));
        }
    }
    ui.separator();
    let left = format!("{:.0} to the end of the route, in a straight line from stop to stop", route.length_left());
    ui.label(format!("{:.0} away", route.next_leg())).on_hover_text(left);
    if ui.button("Skip").on_hover_text("Leave this stop out").clicked()
    {
        action = Some(MapAction::SkipStop);
    }
    return action;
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
