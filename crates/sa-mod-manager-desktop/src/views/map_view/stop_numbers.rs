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
}

impl NumberPlate
{
    /// The number of a stop, beside its marker at `point`.
    fn beside(painter: &egui::Painter, (index, point): (usize, Pos2), radius: f32, is_soon: bool) -> Self
    {
        let ink = if is_soon { NUMBER_COLOR } else { LATER_NUMBER };
        let font = theme::strong_font(&painter.ctx().style(), NUMBER_SIZE);
        let number = painter.layout_no_wrap(index.saturating_add(1).to_string(), font, ink);
        let size = vec2((number.size().x + 9.0).max(PLATE_SIDE), PLATE_SIDE);
        let area = Rect::from_center_size(pos2(point.x - radius * 0.9, point.y + radius * 0.9), size);
        return Self { area, number, is_soon };
    }

    fn draw(self, painter: &egui::Painter)
    {
        let Self { area, number, is_soon } = self;
        let (fill, edge) = if is_soon { (LINE_COLOR, NUMBER_COLOR) } else { (NUMBER_COLOR, LINE_COLOR.gamma_multiply(0.75)) };
        painter.rect(area, PLATE_SIDE / 2.0, fill, Stroke::new(1.5_f32, edge), egui::StrokeKind::Outside);
        let middle = Align2::CENTER_CENTER.anchor_size(area.center(), number.size());
        painter.galley(middle.min, number, LATER_NUMBER);
    }
}

/// The numbers at both ends of a leg that stands out, whether or not they had room among
/// the others: the bright one is where the leg leads to.
pub(super) fn draw_ends(painter: &egui::Painter, map: &ShownMap, route: &MapRoute, placed: Rect, (radius, leg): (f32, usize))
{
    for after in leg.checked_sub(1).into_iter().chain([leg])
    {
        let stop = route.way_ahead().nth(after);
        if let Some((index, place)) = stop.and_then(|(index, stop)| return Some((index, map.place_of(stop.world)?)))
        {
            let point = placed.lerp_inside(place.to_vec2());
            NumberPlate::beside(painter, (index, point), radius, after == leg || after < NUMBERED_STOPS).draw(painter);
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
    pub(super) fn lay_out(painter: &egui::Painter, map: &ShownMap, route: &MapRoute, placed: Rect, (radius, most): (f32, usize)) -> Self
    {
        let canvas = painter.clip_rect();
        let on_screen = |stop: &RouteStop| return map.place_of(stop.world).map(|point| return placed.lerp_inside(point.to_vec2()));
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
            let own = NumberPlate::beside(painter, (*index, *point), radius, is_soon);
            // A number that has to wait gives way to the nearer ones and to the places.
            let is_in_the_way = || {
                return plates.iter().any(|plate| return plate.area.expand(2.0).intersects(own.area))
                    || ahead.iter().any(|(other, _, place)| return other != after && own.area.contains(*place));
            };
            if is_soon || !is_in_the_way()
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
    pub(super) fn draw(self, painter: &egui::Painter)
    {
        for plate in self.plates.into_iter().rev()
        {
            plate.draw(painter);
        }
    }
}
