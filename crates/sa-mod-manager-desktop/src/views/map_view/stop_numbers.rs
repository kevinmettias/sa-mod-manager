//! The numbers of the stops ahead, on small plates beside their markers.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, pos2, vec2};
use super::route_line::{LINE_COLOR, NUMBER_COLOR};
use super::super::super::theme;
use super::super::super::window::{MapRoute, RouteStop, ShownMap};

/// How many of the next stops have their number on a bright plate.
const NUMBERED_STOPS: usize = 9;

const NUMBER_SIZE: f32 = 11.5;
const LATER_NUMBER: Color32 = Color32::from_rgb(222, 240, 250);
const PLATE_SIDE: f32 = 18.0;

struct NumberPlate
{
    area: Rect,
    number: std::sync::Arc<egui::Galley>,
    /// One of the next few stops.
    is_soon: bool,
    /// How many stops come before it.
    after: usize,
}

/// Where a number can be at its marker, in parts of the marker's radius, the best place
/// first. The upper right corner has the count of what is there.
const CORNERS: [[f32; 2]; 4] = [[-0.9, 0.9], [0.9, 0.9], [-0.9, -0.9], [0.0, 1.5]];

impl NumberPlate
{
    /// The number of a stop, beside its marker at `point`: at the first corner that
    /// `is_free`, or at the one where every number is.
    fn beside(painter: &egui::Painter, (index, point): (usize, Pos2), radius: f32, (after, is_soon): (usize, bool), is_free: impl Fn(Rect) -> bool) -> Self
    {
        let ink = if is_soon { NUMBER_COLOR } else { LATER_NUMBER };
        let font = theme::strong_font(&painter.ctx().style(), NUMBER_SIZE);
        let number = painter.layout_no_wrap(index.saturating_add(1).to_string(), font, ink);
        let size = vec2((number.size().x + 9.0).max(PLATE_SIDE), PLATE_SIDE);
        let places = CORNERS.map(|[across, down]| return Rect::from_center_size(pos2(point.x + radius * across, point.y + radius * down), size));
        let [usual, ..] = places;
        let area = places.into_iter().find(|area| return is_free(*area)).unwrap_or(usual);
        return Self { area, number, is_soon, after };
    }

    fn draw(&self, painter: &egui::Painter)
    {
        let Self { area, number, is_soon, .. } = self;
        let (fill, edge) = if *is_soon { (LINE_COLOR, NUMBER_COLOR) } else { (NUMBER_COLOR, LINE_COLOR.gamma_multiply(0.75)) };
        painter.rect(*area, PLATE_SIDE / 2.0, fill, Stroke::new(1.5_f32, edge), egui::StrokeKind::Outside);
        let middle = Align2::CENTER_CENTER.anchor_size(area.center(), number.size());
        painter.galley(middle.min, std::sync::Arc::clone(number), LATER_NUMBER);
    }
}

/// The numbers at both ends of a leg that stands out, where `numbers` has them, or where
/// they had no room among the others: the bright one is where the leg leads to.
pub(super) fn draw_ends(painter: &egui::Painter, map: &ShownMap, route: &MapRoute, placed: Rect, (numbers, radius, leg): (&StopNumbers, f32, usize))
{
    for after in leg.checked_sub(1).into_iter().chain([leg])
    {
        let place = numbers.plates.iter().find(|plate| return plate.after == after).map(|plate| return plate.area);
        let is_there = |area: Rect| return place.is_none_or(|place| return place == area);
        let stop = route.way_ahead().nth(after);
        if let Some((index, place)) = stop.and_then(|(index, stop)| return Some((index, map.place_of(stop.world)?)))
        {
            let point = placed.lerp_inside(place.to_vec2());
            NumberPlate::beside(painter, (index, point), radius, (after, after == leg || after < NUMBERED_STOPS), is_there).draw(painter);
        }
    }
}

/// The numbers that are in sight.
#[derive(Default)]
pub(super) struct StopNumbers
{
    /// The nearest stop comes first.
    plates: Vec<NumberPlate>,
}

impl StopNumbers
{
    /// The numbers of the next `most` stops. `radius` is that of the markers.
    pub(super) fn lay_out(painter: &egui::Painter, map: &ShownMap, route: &MapRoute, placed: Rect, sizes: (f32, usize)) -> Self
    {
        return Self::lay_out_where(painter, route, sizes, |world| return map.place_of(world).map(|point| return placed.lerp_inside(point.to_vec2())));
    }

    /// The same where `on_screen` says at which point of the screen a place of the world is.
    pub(super) fn lay_out_where(painter: &egui::Painter, route: &MapRoute, (radius, most): (f32, usize), on_screen: impl Fn([f64; 2]) -> Option<Pos2>) -> Self
    {
        let canvas = painter.clip_rect();
        let on_screen = |stop: &RouteStop| return on_screen(stop.world);
        let ahead: Vec<(usize, usize, Pos2)> = route
            .way_ahead()
            .take(most)
            .enumerate()
            .filter_map(|(after, (index, stop))| return Some((after, index, on_screen(stop)?)))
            .filter(|(_, _, point)| return canvas.contains(*point))
            .collect();
        let mut plates: Vec<NumberPlate> = Vec::new();
        for (after, index, point) in &ahead
        {
            let is_soon = *after < NUMBERED_STOPS;
            // A number gives way to the nearer ones and to the places.
            let is_free = |area: Rect| {
                return !plates.iter().any(|plate| return plate.area.expand(2.0).intersects(area))
                    && !ahead.iter().any(|(other, _, place)| return other != after && area.contains(*place));
            };
            let own = NumberPlate::beside(painter, (*index, *point), radius, (*after, is_soon), &is_free);
            if is_soon || is_free(own.area)
            {
                plates.push(own);
            }
        }
        return Self { plates };
    }

    pub(super) fn covered(&self) -> impl Iterator<Item = Rect>
    {
        return self.plates.iter().map(|plate| return plate.area);
    }

    /// They lie over the markers, so they are drawn after them, the nearest stop on top.
    pub(super) fn draw(&self, painter: &egui::Painter)
    {
        for plate in self.plates.iter().rev()
        {
            plate.draw(painter);
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;
    use crate::capabilities::world_map::MapMarker;
    use crate::capabilities::world_map::route::{StopOrder, Travel};

    const CANVAS: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(800.0, 600.0) };

    #[test]
    fn the_numbers_of_two_stops_close_together_are_both_read()
    {
        let map = sample_map();
        let Some(first) = map.model.markers.iter().find(|marker| return marker.is_open() && marker.world.is_some()) else
        {
            panic!("the sample has a place with something to do");
        };
        let [x, y] = first.world.unwrap_or_default();
        let place = map.place_of([x, y]).expect("it is on the picture");
        // So far apart that their markers lie half on each other.
        let near = map.world_at(pos2(place.x + 9.0 / CANVAS.width(), place.y + 7.0 / CANVAS.height())).expect("a map of the world");
        let second = MapMarker { item_id: "second".to_string(), world: Some(near), ..first.clone() };
        let markers = [first.clone(), second];
        let route = MapRoute::plan(&map.model, (Travel::Air, StopOrder::Mixed), [x, y], markers.iter()).expect("two stops");

        let context = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(CANVAS), ..Default::default() };
        let _ = context.run(input, |context| {
            let painter = egui::Painter::new(context.clone(), egui::LayerId::background(), CANVAS);
            let numbers = StopNumbers::lay_out(&painter, &map, &route, CANVAS, (12.0, usize::MAX));
            let [one, other] = numbers.plates.as_slice() else
            {
                panic!("two numbers, not {}", numbers.plates.len());
            };
            assert!(!one.area.intersects(other.area), "{:?} lies on {:?}", other.area, one.area);
        });
    }
}
