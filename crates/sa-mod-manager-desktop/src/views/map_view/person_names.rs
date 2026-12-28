//! Who gives what is left to do, named at the marks of a map that is close enough, and
//! the names of the few places that were asked for.
//! Laid out before anything is written on the map, so that the name of a district
//! goes out of the way of these and is not half covered.

use eframe::egui::{self, Pos2, Rect, Vec2, pos2, vec2};
use std::sync::Arc;
use super::category_spotlight::Spotlight;
use super::found_places::name_of;
use super::lettering::{PLATE, PLATE_TEXT};
use super::name_room::{Obstacles, covered_share};
use super::markers::{Marks, Spot, at_opacity};
use super::super::compact_text::{fits_in, with_its_end};
use super::super::super::theme;
use super::super::super::window::ShownMap;
use crate::capabilities::world_map::MarkerState;

/// So near to a marker with the same name, a marker needs none of its own.
const SAME_PERSON_ROOM: f32 = 60.0;

/// A longer name is shortened, but for what it has in brackets.
const LONGEST: f32 = 190.0;

/// The part of a name that may lie over other markers.
const MOST_UNDER_MARKS: f32 = 0.12;

struct PersonName<'m>
{
    spot: &'m Spot,
    category: &'m str,
    plate: Rect,
    letters: Arc<egui::Galley>,
}

/// The names that have the room.
pub(super) struct PersonNames<'m>
{
    names: Vec<PersonName<'m>>,
}

impl<'m> PersonNames<'m>
{
    /// A name is whole or not written: it is not cut off at the edge of the map, and
    /// does not lie under a button or where the player saved.
    pub(super) fn lay_out(painter: &egui::Painter, marks: &'m Marks, map: &'m ShownMap, obstacles: &Obstacles) -> Self
    {
        let mut names: Vec<PersonName<'m>> = Vec::new();
        if !marks.is_named
        {
            return Self { names };
        }
        let font = theme::strong_font(&painter.ctx().style(), theme::TINY_SIZE + 0.5);
        let canvas = painter.clip_rect();
        let mut taken = obstacles.plates.clone();
        let mut named: Vec<(&str, Pos2)> = Vec::new();
        for spot in marks.spots.iter().filter(|spot| return !spot.is_faded)
        {
            let Some(marker) = map.model.markers.get(spot.front).filter(|marker| return marks.are_few || marker.state != MarkerState::Done) else
            {
                continue;
            };
            let point = marks.point_of(spot.at);
            let name = if marks.are_few { Some(name_of(map, spot, marker)) } else { marker.person.as_deref() };
            let Some(person) = name.filter(|_| return canvas.contains(point)) else
            {
                continue;
            };
            // Two places of one person beside each other are named once.
            if named.iter().any(|(name, at)| return *name == person && at.distance(point) < SAME_PERSON_ROOM)
            {
                continue;
            }
            let written = painter.fonts(|fonts| return with_its_end(person, fits_in(fonts, &font, LONGEST)));
            let letters = painter.layout_no_wrap(written, font.clone(), PLATE_TEXT);
            let size = vec2(letters.size().x + 10.0, letters.size().y + 3.0);
            let is_free = |plate: &Rect| {
                let is_seen = canvas.contains_rect(*plate) && !taken.iter().any(|other| return other.intersects(*plate));
                return is_seen && covered_share(*plate, &obstacles.marks) <= MOST_UNDER_MARKS;
            };
            // The selected marker is larger, and its name goes outside of its ring.
            let its_own = marks.chosen().filter(|(at, _)| return at.distance(point) < 1.0);
            let radius = its_own.map_or(marks.reach(), |(_, reach)| return reach);
            let Some(plate) = name_places(point, radius, size).into_iter().find(is_free) else
            {
                continue;
            };
            taken.push(plate);
            named.push((person, point));
            names.push(PersonName { spot, category: &marker.category, plate, letters });
        }
        return Self { names };
    }

    /// What the names of districts leave free.
    pub(super) fn covered(&self) -> impl Iterator<Item = Rect>
    {
        return self.names.iter().map(|name| return name.plate);
    }

    /// A name comes along with a mark that is on its way to its place.
    pub(super) fn draw(&self, painter: &egui::Painter, marks: &Marks, spotlight: &Spotlight)
    {
        for name in &self.names
        {
            let (point, _) = marks.drawn(name.spot);
            let home = marks.point_of(name.spot.at);
            let plate = name.plate.translate(vec2(point.x - home.x, point.y - home.y));
            let painter = at_opacity(painter, spotlight.opacity(spotlight.on(name.category)));
            painter.rect_filled(plate, 5.0, PLATE.gamma_multiply(0.88));
            painter.galley(pos2(plate.left() + 5.0, plate.top() + 1.5), Arc::clone(&name.letters), PLATE_TEXT);
        }
    }
}

/// Where the name of a person can stand at a marker, the best place first:
/// below it, above, to the right and to the left.
pub(super) fn name_places(point: Pos2, radius: f32, size: Vec2) -> [Rect; 4]
{
    let below = radius + 4.0 + size.y / 2.0;
    // The count at the upper right of the marker stays free.
    let aside = radius + 10.0 + size.x / 2.0;
    let places = [vec2(0.0, below), vec2(0.0, -below - 3.0), vec2(aside, 0.0), vec2(-aside, 0.0)];
    return places.map(|place| return Rect::from_center_size(pos2(point.x + place.x, point.y + place.y), size));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::{MapPanelState, MarkerKey, sample_map};

    const PICTURE: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(2000.0, 2000.0) };

    /// Where the names of people stand on a map this close, of which `canvas` is seen.
    fn plates(map: &ShownMap, zoom: f32, canvas: Rect, taken: Vec<Rect>) -> Vec<Rect>
    {
        let mut panel = MapPanelState::default();
        panel.ungrouped = true;
        return plates_in(&panel, map, zoom, canvas, taken);
    }

    fn plates_in(panel: &MapPanelState, map: &ShownMap, zoom: f32, canvas: Rect, taken: Vec<Rect>) -> Vec<Rect>
    {
        let marks = Marks::lay_out(panel, map, PICTURE, zoom);
        let mut plates = Vec::new();
        let _ = egui::Context::default().run(egui::RawInput { screen_rect: Some(PICTURE), ..Default::default() }, |context| {
            let painter = egui::Painter::new(context.clone(), egui::LayerId::background(), canvas);
            let obstacles = Obstacles { marks: marks.covered(canvas), plates: taken.clone(), ..Obstacles::default() };
            plates = PersonNames::lay_out(&painter, &marks, map, &obstacles).covered().collect();
        });
        return plates;
    }

    #[test]
    fn the_name_at_a_marker_covers_neither_it_nor_another_place_for_a_name()
    {
        let (point, radius) = (pos2(200.0, 100.0), 14.0);
        let places = name_places(point, radius, vec2(60.0, 16.0));
        let mark = Rect::from_center_size(point, Vec2::splat(radius * 2.0));
        for (index, place) in places.iter().enumerate()
        {
            assert!(!place.intersects(mark), "{place:?} lies on the marker");
            assert!(places.iter().skip(index + 1).all(|other| return !place.intersects(*other)));
        }
        assert!(places.first().is_some_and(|place| return place.top() > mark.bottom()), "below is tried first");
    }

    #[test]
    fn who_gives_what_is_left_is_told_close_up_and_not_over_what_is_taken()
    {
        let mut map = sample_map();
        let missing = map.model.markers.iter_mut().find(|marker| return marker.state == MarkerState::Missing);
        missing.expect("something is left").person = Some("Giver".to_string());
        assert!(plates(&map, 1.0, PICTURE, Vec::new()).is_empty(), "from afar there is no room for names");
        let told = plates(&map, 8.0, PICTURE, Vec::new());
        let [name] = told.as_slice() else
        {
            panic!("one name, not {}", told.len());
        };
        let moved = plates(&map, 8.0, PICTURE, told.clone());
        assert_eq!(moved.len(), 1, "there are four places for a name");
        assert!(moved.iter().all(|other| return !other.intersects(*name)));
        let cut = Rect::from_min_max(PICTURE.min, pos2(PICTURE.right(), name.center().y));
        let whole = plates(&map, 8.0, cut, Vec::new());
        assert!(whole.iter().all(|plate| return cut.contains_rect(*plate)), "{whole:?} is cut off");
    }

    /// The selected marker is larger than the others and lies above the names.
    #[test]
    fn the_name_at_the_selected_marker_stands_outside_of_its_ring()
    {
        let mut map = sample_map();
        let missing = map.model.markers.iter_mut().find(|marker| return marker.state == MarkerState::Missing).expect("something is left");
        missing.person = Some("Giver".to_string());
        let key = MarkerKey::of(missing);
        let mut panel = MapPanelState::default();
        panel.ungrouped = true;
        panel.selected = Some(key);
        let marks = Marks::lay_out(&panel, &map, PICTURE, 8.0);
        let (point, reach) = marks.chosen().expect("it is selected");
        assert!(reach > marks.radius());
        let ring = Rect::from_center_size(point, Vec2::splat(reach * 2.0));
        let told = plates_in(&panel, &map, 8.0, PICTURE, vec![ring]);
        assert_eq!(told.len(), 1, "it is named still");
        assert!(told.iter().all(|plate| return !plate.intersects(ring)), "{told:?} is under {ring:?}");
    }
}
