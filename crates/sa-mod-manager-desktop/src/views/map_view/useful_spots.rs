//! Places that are no item but serve one, such as the houses that a burglar can rob.
//! They are on the map for as long as that item is selected or pointed at.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2};
use super::super::super::window::{MapPanelState, ShownMap};
use super::markers::look_of;
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::useful_places::UsefulPlaces;

/// Their size, of that of a mark, when they are many. The marks of items lie on them then.
const SMALLER: f32 = 0.42;
/// The same for a handful, each of which counts. They lie on the marks of items.
const SMALLER_OF_FEW: f32 = 0.6;
const FEW: usize = 40;
const SMALLEST: f32 = 2.6;
const REACH: f32 = 4.0;
const EDGE: Color32 = Color32::from_rgb(20, 24, 32);
const EDGE_OF_FEW: Color32 = Color32::WHITE;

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
    are_few: bool,
}

/// The kinds of places that serve this item, with their numbers.
pub(super) fn serving<'m>(map: &'m ShownMap, marker: &MapMarker) -> impl Iterator<Item = (usize, &'m UsefulPlaces)>
{
    let kinds = map.model.landmarks.useful_places.iter().enumerate();
    return kinds.filter(|(_, kind)| return kind.of(marker).next().is_some());
}

impl UsefulSpots
{
    pub(super) fn lay_out(canvas: Rect, panel: &MapPanelState, map: &ShownMap, placed: Rect, radius: f32) -> Self
    {
        return Self::lay_out_where(canvas, panel, map, |place| return Some(placed.lerp_inside(place.to_vec2())), radius);
    }

    /// The same where `on_screen` says at which point of the screen a place of the map is seen.
    pub(super) fn lay_out_where(canvas: Rect, panel: &MapPanelState, map: &ShownMap, on_screen: impl Fn(Pos2) -> Option<Pos2>, radius: f32) -> Self
    {
        let asked = [&panel.selected, &panel.pointed].into_iter().flatten();
        let mut asked: Vec<&MapMarker> = asked.filter_map(|key| return map.model.markers.iter().find(|marker| return key.is(marker))).collect();
        // The selected one is often pointed at too.
        asked.dedup_by(|pointed, selected| return std::ptr::eq(*pointed, *selected));
        // How many there are and not how many are in view, so that they keep their size.
        let count: usize = asked.iter().flat_map(|marker| return serving(map, marker).map(|(_, useful)| return useful.of(marker).count())).sum();
        let are_few = count <= FEW;
        let radius = (radius * if are_few { SMALLER_OF_FEW } else { SMALLER }).max(SMALLEST);
        let room = canvas.expand(radius);
        let mut spots: Vec<(UsefulSpot, Color32)> = Vec::new();
        for marker in asked
        {
            // Both of two items that are asked for can have the same place.
            let earlier = spots.len();
            for (kind, useful) in serving(map, marker)
            {
                let color = look_of(map, &marker.category).color;
                for world in useful.of(marker)
                {
                    let is_known = spots.iter().take(earlier).any(|(spot, _)| return spot.kind == kind && spot.world.map(f64::to_bits) == world.map(f64::to_bits));
                    let at = map.place_of(world).and_then(&on_screen);
                    if let Some(at) = at.filter(|at| return !is_known && room.contains(*at))
                    {
                        spots.push((UsefulSpot { world, at, kind }, color));
                    }
                }
            }
        }
        return Self { spots, radius, are_few };
    }

    /// Whether they are so few that they lie on the marks of items and not under them.
    pub(super) fn are_few(&self) -> bool
    {
        return self.are_few;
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
            let edge = if self.are_few { Stroke::new(2.0_f32, EDGE_OF_FEW) } else { Stroke::new(1.2_f32, EDGE) };
            painter.circle(spot.at, radius, *color, edge);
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
pub(super) fn count_in_words(kind: &UsefulPlaces, marker: &MapMarker) -> String
{
    return match kind.of(marker).count()
    {
        1 => "1, the small dot on the map".to_string(),
        count => format!("{count}, the small dots on the map"),
    };
}
