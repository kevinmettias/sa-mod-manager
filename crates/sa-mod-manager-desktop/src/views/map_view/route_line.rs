//! The route on the map: the line through its stops, the numbers of the next
//! ones, and the bar that leads from stop to stop.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, pos2, vec2};
use super::MapAction;
use super::super::cards::floating_frame;
use super::super::icons::{Icon, icon_button};
use super::super::super::theme;
use super::super::super::window::{MapRoute, RouteStop, ShownMap};

const LINE_COLOR: Color32 = Color32::from_rgb(90, 200, 250);
const LINE_WIDTH: f32 = 2.5;

/// How many of the next stops have their number on the map.
const NUMBERED_STOPS: usize = 9;

const NUMBER_SIZE: f32 = 11.5;
const NUMBER_COLOR: Color32 = Color32::from_rgb(8, 22, 34);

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
        let font = theme::strong_font(&painter.ctx().style(), NUMBER_SIZE);
        let galley = painter.layout_no_wrap(number, font, NUMBER_COLOR);
        let plate = Rect::from_center_size(pos2(point.x - radius * 0.9, point.y + radius * 0.9), vec2(18.0, 18.0));
        painter.rect(plate, 9.0, LINE_COLOR, Stroke::new(1.5_f32, NUMBER_COLOR), egui::StrokeKind::Outside);
        painter.galley(plate.center() - galley.size() / 2.0, galley, NUMBER_COLOR);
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
        floating_frame(ui).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                match route.next_stop()
                {
                    Some(stop) => action = stop_controls(ui, map, route, stop),
                    None =>
                    {
                        ui.label("Nothing on this route is missing in this save.");
                    }
                }
                if icon_button(ui, Icon::Close, "End the route").clicked()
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
    if step_button(ui, route.can_step(false), Icon::ChevronLeft, "The stop before (P)")
    {
        action = Some(MapAction::StepRoute(false));
    }
    let text = format!("Stop {number} of {}", route.stops().len());
    if ui.button(text).on_hover_text("Show this stop").clicked()
    {
        action = Some(MapAction::ShowStop);
    }
    if step_button(ui, route.can_step(true), Icon::ChevronRight, "The stop after (N)")
    {
        action = Some(MapAction::StepRoute(true));
    }
    let marker = stop.missing.first().and_then(|key| {
        return map.model.markers.iter().find(|marker| return key.is(marker));
    });
    if let Some(marker) = marker
    {
        ui.label(theme::strong(ui, shortened(&marker.item_name), theme::BODY_SIZE)).on_hover_text(&marker.item_name);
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
