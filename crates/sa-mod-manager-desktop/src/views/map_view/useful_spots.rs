//! Places that are no item but serve one, such as the houses that a burglar can rob.
//! They are on the map for as long as that item is selected or pointed at.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2};
use super::super::super::window::{MapPanelState, ShownMap};
use super::markers::look_of;
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::useful_places::UsefulPlaces;

/// Their size, of that of a mark: they are many, and the marks of items lie on them.
const SMALLER: f32 = 0.42;
const SMALLEST: f32 = 2.6;
const REACH: f32 = 4.0;
const EDGE: Color32 = Color32::from_rgb(20, 24, 32);

/// One such place on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct UsefulSpot
{
    world: [f64; 2],
    at: Pos2,
    /// What it is one of, by its place in the model's list.
    kind: usize,
}

pub(super) struct UsefulSpots
{
    /// With the colour of the item they serve.
    spots: Vec<(UsefulSpot, Color32)>,
    radius: f32,
}

/// The kinds of places that serve this item, with their numbers.
pub(super) fn serving<'m>(map: &'m ShownMap, marker: &MapMarker) -> impl Iterator<Item = (usize, &'m UsefulPlaces)>
{
    let kinds = map.model.landmarks.useful_places.iter().enumerate();
    return kinds.filter(|(_, kind)| return !kind.places.is_empty() && kind.serves(marker));
}

impl UsefulSpots
{
    pub(super) fn lay_out(canvas: Rect, panel: &MapPanelState, map: &ShownMap, placed: Rect, radius: f32) -> Self
    {
        let radius = (radius * SMALLER).max(SMALLEST);
        let asked = [&panel.selected, &panel.pointed].into_iter().flatten();
        let asked = asked.filter_map(|key| return map.model.markers.iter().find(|marker| return key.is(marker)));
        let room = canvas.expand(radius);
        let mut spots: Vec<(UsefulSpot, Color32)> = Vec::new();
        let mut known = Vec::new();
        for marker in asked
        {
            for (kind, useful) in serving(map, marker)
            {
                if known.contains(&kind)
                {
                    continue;
                }
                known.push(kind);
                let color = look_of(map, &marker.category).color;
                let on_screen = useful.places.iter().filter_map(|world| {
                    let at = placed.lerp_inside(map.place_of(*world)?.to_vec2());
                    return room.contains(at).then_some((UsefulSpot { world: *world, at, kind }, color));
                });
                spots.extend(on_screen);
            }
        }
        return Self { spots, radius };
    }

    /// What names stay clear of.
    pub(super) fn covered(&self) -> impl Iterator<Item = Rect>
    {
        return self.spots.iter().map(|(spot, _)| return Rect::from_center_size(spot.at, Vec2::splat(self.radius * 2.0)));
    }

    /// The place under the pointer, the nearest of several.
    pub(super) fn at(&self, pointer: Pos2) -> Option<UsefulSpot>
    {
        let near = self.spots.iter().map(|(spot, _)| return (spot.at.distance(pointer), spot));
        let near = near.filter(|(distance, _)| return *distance <= self.radius + REACH);
        return near.min_by(|left, right| return left.0.total_cmp(&right.0)).map(|(_, spot)| return *spot);
    }

    pub(super) fn draw(&self, painter: &egui::Painter, pointed: Option<UsefulSpot>)
    {
        for (spot, color) in &self.spots
        {
            let radius = if pointed == Some(*spot) { self.radius * 1.5 } else { self.radius };
            painter.circle_filled(pos2(spot.at.x, spot.at.y + 0.6), radius + 1.8, Color32::from_black_alpha(80));
            painter.circle(spot.at, radius, *color, Stroke::new(1.2_f32, EDGE));
        }
    }
}

/// What the pointer is told of such a place.
pub(super) fn useful_text(map: &ShownMap, spot: &UsefulSpot) -> String
{
    let Some(kind) = map.model.landmarks.useful_places.get(spot.kind) else
    {
        return String::new();
    };
    let district = map.model.district_at(spot.world).map(|name| return format!(", {name}")).unwrap_or_default();
    let note = kind.spec.note.as_ref().map(|note| return format!("\n{note}")).unwrap_or_default();
    return format!("{}{district}{note}", kind.spec.name);
}

/// The line of the card that says what the small spots are.
pub(super) fn count_in_words(kind: &UsefulPlaces) -> String
{
    return format!("{}, the small dots on the map", kind.places.len());
}
