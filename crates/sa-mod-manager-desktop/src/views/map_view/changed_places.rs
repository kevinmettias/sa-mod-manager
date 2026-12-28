//! The places where a newer save did something, over all other marks: a green
//! tick where something was done, a ring round what opened. They are there
//! whatever the filters hide, until the card about them is closed.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use std::collections::BTreeMap;
use super::mark_motion::beat;
use super::markers::{draw_count, look_of_marker};
use super::super::icons::Icon;
use super::super::state_marks::Standing;
use super::super::super::theme::colors;
use super::super::super::window::{MapPanelState, ShownMap};

/// The least and the largest radius of a tick.
const SMALLEST: f32 = 7.5;
const LARGEST: f32 = 12.0;

/// How far a beat goes out.
const WAVE: f32 = 30.0;

/// What changed at one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChangedPlace
{
    /// How many were done there.
    done: usize,
    /// The first marker that opened there.
    opened: Option<usize>,
}

/// Every place where something changed, with its point on the picture. What the
/// open card is about has its own mark.
fn changed_places(panel: &MapPanelState, map: &ShownMap) -> Vec<(Pos2, ChangedPlace)>
{
    let mut places: BTreeMap<[u64; 2], (Pos2, ChangedPlace)> = BTreeMap::new();
    for change in panel.changes.iter().flat_map(|changes| return changes.all())
    {
        let marker = map.model.markers.get(change.marker);
        let Some((marker, world, at)) = marker.and_then(|marker| return Some((marker, marker.world?, map.place(marker)?))) else
        {
            continue;
        };
        if panel.selected.as_ref().is_some_and(|key| return key.is(marker))
        {
            continue;
        }
        let (_, place) = places.entry(world.map(f64::to_bits)).or_insert((at, ChangedPlace { done: 0, opened: None }));
        if change.is_done
        {
            place.done = place.done.saturating_add(1);
        }
        else
        {
            place.opened = place.opened.or(Some(change.marker));
        }
    }
    return places.into_values().collect();
}

pub(super) fn draw_changed_places(ui: &egui::Ui, painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, (placed, radius): (Rect, f32))
{
    let places = changed_places(panel, map);
    if places.is_empty()
    {
        return;
    }
    let [green, blue] = [colors(ui).done, colors(ui).accent];
    let radius = radius.clamp(SMALLEST, LARGEST);
    let what: Vec<(usize, Option<usize>)> = places.iter().map(|(_, place)| return (place.done, place.opened)).collect();
    let part = beat(painter.ctx(), egui::Id::new("map_changes_beat"), what);
    let in_sight = painter.clip_rect().expand(WAVE);
    let points = places.into_iter().map(|(at, place)| return (placed.lerp_inside(at.to_vec2()), place));
    let mut points: Vec<(Pos2, ChangedPlace)> = points.filter(|(point, _)| return in_sight.contains(*point)).collect();
    // What was done lies above what opened.
    points.sort_by_key(|(_, place)| return place.done > 0);
    for (point, place) in &points
    {
        let color = if place.done > 0 { green } else { blue };
        if let Some(part) = part
        {
            let left = 1.0 - part;
            painter.circle_stroke(*point, radius + part * WAVE, Stroke::new(4.0 * left, color.gamma_multiply(0.9 * left)));
        }
        if place.done > 0
        {
            painter.circle_filled(*point, radius + 3.0, Color32::from_black_alpha(130));
            painter.circle(*point, radius, green, Stroke::new(2.0_f32, Color32::WHITE));
            Icon::Check.paint(painter, *point, radius * 1.45, Color32::WHITE);
            if place.done > 1
            {
                draw_count(painter, egui::pos2(point.x + radius, point.y - radius), place.done);
            }
        }
        else if let Some(marker) = place.opened.and_then(|index| return map.model.markers.get(index))
        {
            painter.circle_filled(*point, radius + 6.5, Color32::from_black_alpha(130));
            painter.circle_stroke(*point, radius + 4.5, Stroke::new(3.0_f32, blue));
            look_of_marker(map, marker).paint_marker(painter, *point, radius, Standing::of(marker));
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::{MapChanges, sample_map};
    use crate::capabilities::world_map::MarkerState;

    #[test]
    fn a_place_is_marked_once_for_everything_that_was_done_there()
    {
        let mut map = sample_map();
        let world = map.model.markers.first().and_then(|marker| return marker.world);
        for marker in map.model.markers.iter_mut().take(2)
        {
            (marker.state, marker.world) = (MarkerState::Done, world);
        }
        let mut panel = MapPanelState::default();
        panel.changes = Some(MapChanges::sample(&map, &[0, 1, 3]));
        let places: Vec<ChangedPlace> = changed_places(&panel, &map).into_iter().map(|(_, place)| return place).collect();
        assert_eq!(places, [ChangedPlace { done: 2, opened: None }], "and one without a place is only in the list");
        panel.select(map.model.markers.first().expect("the sample has markers"));
        let places: Vec<ChangedPlace> = changed_places(&panel, &map).into_iter().map(|(_, place)| return place).collect();
        assert_eq!(places, [ChangedPlace { done: 1, opened: None }]);
    }
}
