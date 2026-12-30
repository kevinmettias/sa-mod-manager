//! The other places where something can be begun: the next taxi, the next hospital.
//! The nearest one has the mark of the item. These are smaller, and a click lets one
//! of them stand for it.

use std::collections::{BTreeMap, BTreeSet};
use eframe::egui::{self, Pos2, Rect, Vec2};
use super::super::super::window::{MapPanelState, ShownMap};
use super::super::state_marks::Standing;
use super::markers::{look_of_marker, urgency_of};
use crate::capabilities::search_words::SearchWords;
use crate::capabilities::world_map::{MapMarker, MarkerState};

/// From this zoom on they are all shown, before only those of the item in question.
const SHOWN_ZOOM: f32 = 1.7;
/// Their size, of that of a mark.
const SMALLER: f32 = 0.7;
const REACH: f32 = 3.0;

/// One place that is not the one that stands for its items.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FurtherPlace
{
    pub(super) world: [f64; 2],
    /// On the screen.
    at: Pos2,
    /// The item that is to be told of first, by its place in the model's list.
    pub(super) marker: usize,
}

pub(super) struct FurtherPlaces
{
    places: Vec<FurtherPlace>,
    radius: f32,
}

impl FurtherPlaces
{
    pub(super) fn lay_out(panel: &MapPanelState, map: &ShownMap, placed: Rect, zoom: f32, radius: f32) -> Self
    {
        return Self::lay_out_where(panel, map, |place| return Some(placed.lerp_inside(place.to_vec2())), (zoom, radius));
    }

    /// The same where `on_screen` says at which point of the screen a place of the map is seen.
    pub(super) fn lay_out_where(panel: &MapPanelState, map: &ShownMap, on_screen: impl Fn(Pos2) -> Option<Pos2>, (zoom, radius): (f32, f32)) -> Self
    {
        let key = |world: [f64; 2]| return world.map(f64::to_bits);
        let is_asked = |marker: &MapMarker| return [&panel.selected, &panel.pointed].into_iter().flatten().any(|key| return key.is(marker));
        let search = panel.search.trim();
        let words = (!search.is_empty()).then(|| return SearchWords::new(search));
        let shown = || return map.model.markers.iter().enumerate().filter(|(_, marker)| return is_asked(marker) || panel.shows_with(map, marker, words.as_ref()));
        let marked: BTreeSet<[u64; 2]> = shown().filter_map(|(_, marker)| return marker.world.map(key)).collect();
        let mut places: BTreeMap<[u64; 2], FurtherPlace> = BTreeMap::new();
        let told = shown().filter(|(_, marker)| return is_asked(marker) || (zoom >= SHOWN_ZOOM && marker.state != MarkerState::Done));
        for (index, marker) in told
        {
            for world in marker.others.iter().map(|other| return other.world).filter(|world| return !marked.contains(&key(*world)))
            {
                let Some(at) = map.place_of(world).and_then(&on_screen) else
                {
                    continue;
                };
                let place = FurtherPlace { world, at, marker: index };
                let known = places.entry(key(world)).or_insert(place);
                let urgency = map.model.markers.get(known.marker).map_or(0, urgency_of);
                if urgency_of(marker) > urgency
                {
                    known.marker = index;
                }
            }
        }
        return Self { places: places.into_values().collect(), radius: radius * SMALLER };
    }

    /// What names stay clear of.
    pub(super) fn covered(&self) -> impl Iterator<Item = Rect>
    {
        return self.places.iter().map(|place| return Rect::from_center_size(place.at, Vec2::splat(self.radius * 2.0)));
    }

    /// The place under the pointer, the nearer one of two.
    pub(super) fn at(&self, pointer: Pos2) -> Option<FurtherPlace>
    {
        let near = self.places.iter().map(|place| return (place.at.distance(pointer), place));
        let near = near.filter(|(distance, _)| return *distance <= self.radius + REACH);
        return near.min_by(|left, right| return left.0.total_cmp(&right.0)).map(|(_, place)| return *place);
    }

    pub(super) fn draw(&self, painter: &egui::Painter, map: &ShownMap)
    {
        for place in self.places.iter().filter(|place| return painter.clip_rect().contains(place.at))
        {
            if let Some(marker) = map.model.markers.get(place.marker)
            {
                look_of_marker(map, marker).paint_marker(painter, place.at, self.radius, Standing::of(marker));
            }
        }
    }
}

/// What the pointer is told of such a place.
pub(super) fn further_text(map: &ShownMap, place: &FurtherPlace) -> String
{
    let Some(marker) = map.model.markers.get(place.marker) else
    {
        return String::new();
    };
    let is_there = |world: [f64; 2]| return world.map(f64::to_bits) == place.world.map(f64::to_bits);
    let there = marker.others.iter().find(|other| return is_there(other.world)).and_then(|other| return other.area.as_deref());
    let there = there.map(|area| return format!(", {area}")).unwrap_or_default();
    return format!("{}{there}\nIt can be begun here too. A click takes this place instead of the nearest.", map.category_name(&marker.category));
}
