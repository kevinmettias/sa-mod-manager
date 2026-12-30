//! The places where a newer save did something, over all other marks: a green
//! tick where something was done, a ring round what opened, and one that is filled
//! as far as it is round what is further along. They are there whatever the filters
//! hide, until the card about them is closed. What one time of playing brought is
//! marked in the same way.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use crate::capabilities::progress::ItemSteps;
use std::collections::BTreeMap;
use super::mark_motion::beat;
use super::markers::{draw_count, look_of_marker};
use super::painted_sign::PaintedSign;
use super::super::hint::Said;
use super::super::hints;
use super::super::icons::{Icon, arc};
use super::super::state_marks::Standing;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, News, ShownMap};
use crate::capabilities::world_map::MapMarker;

/// The least and the largest radius of a tick.
const SMALLEST: f32 = 7.5;
const LARGEST: f32 = 12.0;

/// How far a beat goes out.
const WAVE: f32 = 30.0;

/// The width of the ring round what is left to do, and its middle from the edge of the mark.
const RING: f32 = 3.0;
const RING_OUT: f32 = 4.5;

/// What changed at one place.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ChangedPlace
{
    /// How many were done there.
    done: usize,
    /// The first marker there that is further along or opened, with how much of its ring
    /// is filled.
    left: Option<(usize, f32)>,
}

/// Those in sight, with their points on the canvas.
pub(super) struct ChangedPlaces
{
    radius: f32,
    points: Vec<(Pos2, ChangedPlace)>,
    /// What changed anywhere, which starts the beat when it is another.
    news: Vec<(usize, Option<usize>)>,
    /// The running game did it, and no save has it yet.
    is_unsaved: bool,
}

/// Every place where something changed, with its point on the picture. What the
/// open card is about has its own mark.
fn changed_places(panel: &MapPanelState, map: &ShownMap) -> Vec<(Pos2, ChangedPlace)>
{
    let mut places: BTreeMap<[u64; 2], (Pos2, ChangedPlace)> = BTreeMap::new();
    let all = panel.changes.iter().flat_map(|changes| return changes.all().iter().map(move |change| return (changes, change)));
    for (changes, change) in all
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
        let (_, place) = places.entry(world.map(f64::to_bits)).or_insert((at, ChangedPlace { done: 0, left: None }));
        match change.news
        {
            News::Done => place.done = place.done.saturating_add(1),
            News::Further { .. } =>
            {
                let steps = changes.steps_of(map, marker);
                place.left = place.left.or_else(|| return Some((change.marker, steps.map_or(0.0, ItemSteps::share))));
            }
            News::Opened => place.left = place.left.or(Some((change.marker, 1.0))),
        }
    }
    return places.into_values().collect();
}

/// What the tick or the ring over a mark says, for the card of that mark.
fn changed_in_words(panel: &MapPanelState, map: &ShownMap, marker: &MapMarker) -> Option<&'static str>
{
    let place = marker.world?;
    if panel.selected.as_ref().is_some_and(|key| return key.is(marker))
    {
        return None;
    }
    let is_here = |index: usize| return map.model.markers.get(index).is_some_and(|other| return other.world == Some(place));
    let changes = panel.changes.as_ref()?;
    let here: Vec<News> = changes.all().iter().filter(|change| return is_here(change.marker)).map(|change| return change.news).collect();
    // On the map a tick lies over a ring too.
    let shown = here.iter().find(|news| return **news == News::Done).or(here.first())?;
    let is_unsaved = changes.is_unsaved;
    return Some(match (shown, is_unsaved)
    {
        (News::Done, true) => "The green tick: something was done here while you play, and is not saved yet.",
        (News::Done, false) => "The green tick: something was done here since the save before.",
        (News::Further { .. }, true) => "The blue ring: this is further along while you play, and not saved yet; the ring is filled as far.",
        (News::Further { .. }, false) => "The blue ring: this is further along than in the save before, and the ring is filled as far.",
        (News::Opened, true) => "The blue ring: something opened up here while you play, and is not saved yet.",
        (News::Opened, false) => "The blue ring: something opened up here since the save before.",
    });
}

/// The same as a line of that card, where there is something to say.
pub(super) fn changed_line(ui: &mut egui::Ui, panel: &MapPanelState, map: &ShownMap, marker: &MapMarker)
{
    if let Some(words) = changed_in_words(panel, map, marker)
    {
        ui.separator();
        ui.add(egui::Label::new(theme::muted(ui, words)).wrap());
    }
}

impl ChangedPlaces
{
    /// `radius` is that of the markers.
    pub(super) fn lay_out(canvas: Rect, panel: &MapPanelState, map: &ShownMap, placed: Rect, radius: f32) -> Self
    {
        return Self::lay_out_where(canvas, panel, map, |at| return Some(placed.lerp_inside(at.to_vec2())), radius);
    }

    /// The same where `on_screen` says at which point of the screen a place of the map is seen.
    pub(super) fn lay_out_where(canvas: Rect, panel: &MapPanelState, map: &ShownMap, on_screen: impl Fn(Pos2) -> Option<Pos2>, radius: f32) -> Self
    {
        let places = changed_places(panel, map);
        let news = places.iter().map(|(_, place)| return (place.done, place.left.map(|(marker, _)| return marker))).collect();
        let in_sight = canvas.expand(WAVE);
        let points = places.into_iter().filter_map(|(at, place)| return Some((on_screen(at)?, place)));
        let mut points: Vec<(Pos2, ChangedPlace)> = points.filter(|(point, _)| return in_sight.contains(*point)).collect();
        // What was done lies above what is left.
        points.sort_by_key(|(_, place)| return place.done > 0);
        let is_unsaved = panel.changes.as_ref().is_some_and(|changes| return changes.is_unsaved);
        return Self { radius: radius.clamp(SMALLEST, LARGEST), points, news, is_unsaved };
    }

    /// The room their marks take, where no name should stand.
    pub(super) fn covered(&self) -> impl Iterator<Item = Rect>
    {
        let side = 2.0 * (self.radius + RING_OUT + RING / 2.0);
        return self.points.iter().map(move |(point, _)| return Rect::from_center_size(*point, egui::Vec2::splat(side)));
    }

    /// The tick or the ring that the pointer is on, where nothing else of the map lies under it.
    pub(super) fn sign_at(&self, pointer: Pos2) -> Option<PaintedSign>
    {
        let reach = self.radius + RING_OUT;
        let (point, place) = self.points.iter().rev().find(|(point, _)| return point.distance(pointer) <= reach)?;
        let name = match (place.done, place.left)
        {
            (1.., _) if self.is_unsaved => "Done while you play, not saved yet",
            (1.., _) => "Something was done here",
            (_, Some((_, share))) if share < 1.0 => "Further along here",
            _ => "Something opened up here",
        };
        let room = Rect::from_center_size(*point, egui::Vec2::splat(2.0 * reach));
        return Some(PaintedSign::new(room, Said::from(&hints::map::CHANGED_PLACE).named(name)));
    }

    pub(super) fn draw(self, ui: &egui::Ui, painter: &egui::Painter, map: &ShownMap)
    {
        if self.news.is_empty()
        {
            return;
        }
        let part = beat(painter.ctx(), egui::Id::new("map_changes_beat"), self.news);
        draw_marks(painter, map, &self.points, self.radius, part, [colors(ui).done, colors(ui).accent]);
    }
}

fn draw_marks(painter: &egui::Painter, map: &ShownMap, points: &[(Pos2, ChangedPlace)], radius: f32, part: Option<f32>, [green, blue]: [Color32; 2])
{
    for (point, place) in points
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
        else if let Some((marker, share)) = place.left.and_then(|(index, share)| return Some((map.model.markers.get(index)?, share)))
        {
            painter.circle_filled(*point, radius + RING_OUT + 2.0, Color32::from_black_alpha(if share < 1.0 { 200 } else { 130 }));
            if share < 1.0
            {
                painter.circle_stroke(*point, radius + RING_OUT, Stroke::new(RING, blue.gamma_multiply(0.3)));
                painter.add(egui::Shape::line(arc(*point, radius + RING_OUT, -0.25, share - 0.25), Stroke::new(RING, blue)));
            }
            else
            {
                painter.circle_stroke(*point, radius + RING_OUT, Stroke::new(RING, blue));
            }
            look_of_marker(map, marker).paint_marker(painter, *point, radius, Standing::of(marker));
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::{MapChanges, sample_map};
    use crate::capabilities::progress::item_key;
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
        assert_eq!(places, [ChangedPlace { done: 2, left: None }], "and one without a place is only in the list");
        let told = |panel: &MapPanelState, index: usize| return map.model.markers.get(index).and_then(|marker| return changed_in_words(panel, &map, marker));
        assert!(told(&panel, 0).is_some_and(|words| return words.contains("green tick")) && told(&panel, 2).is_none(), "{:?} {:?}", told(&panel, 0), told(&panel, 2));
        // What the running game did and no save has yet says so, on the mark and on its card.
        let mut unsaved = MapChanges::sample(&map, &[0, 1, 3]);
        unsaved.is_unsaved = true;
        panel.changes = Some(unsaved);
        assert!(told(&panel, 0).is_some_and(|words| return words.contains("not saved yet")), "{:?}", told(&panel, 0));
        let marked = ChangedPlaces::lay_out(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0)), &panel, &map, Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0)), 8.0);
        let sign = marked.points.first().and_then(|(point, _)| return marked.sign_at(*point));
        assert!(sign.is_some() && marked.is_unsaved, "the mark says that it is not saved yet");
        panel.select(map.model.markers.first().expect("the sample has markers"));
        let places: Vec<ChangedPlace> = changed_places(&panel, &map).into_iter().map(|(_, place)| return place).collect();
        assert_eq!(places, [ChangedPlace { done: 1, left: None }]);
    }

    #[test]
    fn what_is_further_along_fills_its_ring_as_far()
    {
        let mut map = sample_map();
        let steps = ItemSteps { called: "fares".to_string(), done: 11, count: 44, next: None };
        map.model.progress.steps.insert(item_key("tags", "tag-2"), steps);
        let mut panel = MapPanelState::default();
        panel.changes = Some(MapChanges::sample_further(&map, (1, 3)));
        let places: Vec<ChangedPlace> = changed_places(&panel, &map).into_iter().map(|(_, place)| return place).collect();
        assert_eq!(places, [ChangedPlace { done: 0, left: Some((1, 0.25)) }]);
    }
}
