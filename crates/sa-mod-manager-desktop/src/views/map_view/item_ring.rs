//! The ring that opens around a mark with several items: an icon for each of them,
//! so that one can be looked at and clicked by itself. It opens once the pointer has
//! rested on the mark, and stays for as long as the pointer is on it.

use eframe::egui::emath::easing::cubic_out;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::Duration;
use super::hover_card::own_part;
use super::lettering::{PLATE_EDGE, PLATE_TEXT};
use super::markers::{HOVER_GROWTH, Hit, Marks, draw_marker};
use super::super::state_marks::Standing;
use super::super::super::theme;
use super::super::super::window::{MapPanelState, ShownMap};
use crate::capabilities::progress::common_name;

/// How long the pointer rests on a mark before its ring opens, and how long the ring
/// waits for a pointer that has left it, in seconds.
const REST: f64 = 0.32;
const GRACE: f64 = 0.22;

/// How long the icons take to their places, and how much of that the last one
/// starts later than the first.
const OPENING: f32 = 0.2;
const LAG: f32 = 0.6;

/// More items than these make no ring: a click on their mark goes closer.
const MOST_ITEMS: usize = 24;
/// So many stand in one ring, and more in two.
const MOST_IN_ONE: usize = 14;
/// How many of those in two rings stand in the inner one.
const INNER_SHARE: f32 = 0.36;

/// Half the size of an icon in the ring, and the room each has along it.
const ICON: f32 = 12.5;
const ICON_ROOM: f32 = 33.0;
/// What stays free between the mark and the icons, and beyond the icons.
const AROUND_MARK: f32 = 15.0;
const EDGE: f32 = 8.0;
/// How far beside an icon, and beside the ring, the pointer still is on it.
const ICON_REACH: f32 = 4.0;
const RING_REACH: f32 = 10.0;

const WIDEST_LABEL: f32 = 180.0;
const LABEL_EDGES: Vec2 = vec2(7.0, 3.0);
/// How far a name is from the ground of the ring, and from the name below it.
const FROM_RING: f32 = 7.0;
const BETWEEN_LABELS: f32 = 2.0;
/// The ground of the ring and of its names: nothing of the map shows through it.
const GROUND: Color32 = Color32::from_rgb(18, 22, 30);
/// What waits or is done is named in this.
const QUIET: Color32 = Color32::from_rgb(158, 170, 187);

/// How long the pointer has been on a mark, and whether that opened its ring.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rest
{
    mark: Option<Hit>,
    since: f64,
    is_open: bool,
    /// When the pointer left the open ring.
    left: Option<f64>,
}

impl Rest
{
    /// `on` is the mark under the pointer that a ring can open around, and `is_held`
    /// whether the pointer is on the ring that is open.
    fn next(self, now: f64, on: Option<Hit>, is_held: bool) -> Self
    {
        if self.is_open && is_held
        {
            return Self { left: None, ..self };
        }
        let left = self.left.unwrap_or(now);
        if self.is_open && now - left < GRACE
        {
            return Self { left: Some(left), ..self };
        }
        if self.is_open || on.is_none() || on != self.mark
        {
            return Self { mark: on, since: now, is_open: false, left: None };
        }
        return Self { is_open: now - self.since >= REST, ..self };
    }

    /// When something changes though the pointer stands still.
    fn wakes_in(&self, now: f64) -> Option<Duration>
    {
        let wait = match (self.is_open, self.left)
        {
            (true, Some(left)) => left + GRACE - now,
            (false, _) if self.mark.is_some() => self.since + REST - now,
            _ => return None,
        };
        return Some(Duration::from_secs_f64(wait.max(0.0)));
    }
}

/// What is kept from one frame to the next.
#[derive(Clone, Copy, Default)]
struct Kept
{
    /// How the marks were drawn: on a map of another size, or for another camera, they are others.
    drawn_as: u64,
    rest: Rest,
    /// The mark whose ring is seen, also while it closes.
    seen: Option<Hit>,
}

/// What the pointer does on the map.
pub(super) struct Pointing
{
    pub(super) at: Option<Pos2>,
    pub(super) on: Option<Hit>,
    /// The map is dragged, or a click means something else now.
    pub(super) is_busy: bool,
}

/// What of an open ring is under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Held
{
    /// The item at this place in the model's list.
    Item(usize),
    /// The mark in the middle.
    Mark(Hit),
    Ground,
}

struct Seat
{
    item: usize,
    at: Pos2,
    /// In a ring that has room for names.
    label: Option<(Rect, Arc<egui::Galley>)>,
}

pub(super) struct ItemRing
{
    mark: Hit,
    middle: Pos2,
    /// Half the size of the mark in the middle.
    core: f32,
    /// How far the rings are from the middle, and how far the ground behind them reaches.
    orbits: Vec<f32>,
    reach: f32,
    seats: Vec<Seat>,
    /// How far it has opened, from 0 to 1.
    shown: f32,
    is_open: bool,
}

impl ItemRing
{
    /// The ring that is seen in this frame, and whether one is about to open.
    pub(super) fn follow(painter: &egui::Painter, marks: &Marks, map: &ShownMap, pointing: &Pointing) -> (Option<Self>, bool)
    {
        let context = painter.ctx();
        let id = egui::Id::new("map_item_ring");
        let drawn_as = marks.drawn_as();
        let kept: Kept = context.data(|data| return data.get_temp(id)).unwrap_or_default();
        let kept = if kept.drawn_as == drawn_as { kept } else { Kept { drawn_as, ..Kept::default() } };
        let is_held = !pointing.is_busy && kept.rest.is_open && {
            let open = kept.rest.mark.and_then(|mark| return Self::around(painter, marks, map, mark));
            open.zip(pointing.at).is_some_and(|(ring, pointer)| return ring.holds(pointer))
        };
        let on = pointing.on.filter(|mark| return !pointing.is_busy && has_ring(marks.items_at(*mark).len()));
        let now = context.input(|input| return input.time);
        let rest = kept.rest.next(now, on, is_held);
        let seconds = if context.style().animation_time > 0.0 { OPENING } else { 0.0 };
        let shown = context.animate_bool_with_time(id.with("open"), rest.is_open, seconds);
        let seen = if rest.is_open { rest.mark } else { kept.seen.filter(|_| return shown > 0.0) };
        context.data_mut(|data| data.insert_temp(id, Kept { drawn_as, rest, seen }));
        if let Some(wait) = rest.wakes_in(now)
        {
            context.request_repaint_after(wait);
        }
        let ring = seen.and_then(|mark| return Self::around(painter, marks, map, mark));
        let ring = ring.map(|ring| return Self { shown, is_open: rest.is_open, ..ring });
        return (ring, rest.mark.is_some() && !rest.is_open);
    }

    fn around(painter: &egui::Painter, marks: &Marks, map: &ShownMap, mark: Hit) -> Option<Self>
    {
        let items = marks.items_at(mark);
        if !has_ring(items.len())
        {
            return None;
        }
        let room = marks.room_of(mark)?;
        let core = room.width() / 2.0;
        let orbits = orbits_for(items.len(), core + AROUND_MARK + ICON);
        let reach = orbits.last().map_or(0.0, |(radius, _)| return *radius) + ICON + EDGE;
        let places: Vec<Vec2> = orbits.iter().flat_map(|(radius, count)| return places_on(*radius, *count)).collect();
        let names = if items.len() <= MOST_IN_ONE { names(painter, map, &items) } else { Vec::new() };
        let sizes: Vec<Vec2> = names.iter().map(|letters| return plate_of(letters)).collect();
        let plates = label_plates(&places, &sizes, reach);
        let ground = Rect::from_center_size(Pos2::ZERO, Vec2::splat(reach * 2.0));
        let middle = whole_within(painter.clip_rect(), room.center(), plates.iter().fold(ground, |room, plate| return room.union(*plate)));
        let mut labels = plates.into_iter().map(|plate| return plate.translate(middle.to_vec2())).zip(names);
        let seat = |(item, place): (usize, Vec2)| return Seat { item, at: pos2(middle.x + place.x, middle.y + place.y), label: labels.next() };
        let seats = items.into_iter().zip(places).map(seat).collect();
        let orbits = orbits.into_iter().map(|(radius, _)| return radius).collect();
        return Some(Self { mark, middle, core, orbits, reach, seats, shown: 1.0, is_open: true });
    }

    /// What of the ring is under the pointer, if it is open and the pointer is on it.
    pub(super) fn held(&self, pointer: Pos2) -> Option<Held>
    {
        if !self.is_open || !self.holds(pointer)
        {
            return None;
        }
        let near = self.seats.iter().map(|seat| return (seat.at.distance(pointer), seat));
        let icon = near.filter(|(distance, _)| return *distance <= ICON + ICON_REACH).min_by(|(one, _), (other, _)| return one.total_cmp(other));
        let label = || return self.seats.iter().find(|seat| return seat.label.as_ref().is_some_and(|(plate, _)| return plate.contains(pointer)));
        if let Some(seat) = icon.map(|(_, seat)| return seat).or_else(label)
        {
            return Some(Held::Item(seat.item));
        }
        return Some(if self.middle.distance(pointer) <= self.core + ICON_REACH { Held::Mark(self.mark) } else { Held::Ground });
    }

    fn holds(&self, pointer: Pos2) -> bool
    {
        let is_named = |seat: &Seat| return seat.label.as_ref().is_some_and(|(plate, _)| return plate.expand(ICON_REACH).contains(pointer));
        return self.middle.distance(pointer) <= self.reach + RING_REACH || self.seats.iter().any(is_named);
    }

    /// Whether the name of every item stands beside its icon.
    pub(super) fn names_all(&self) -> bool
    {
        return self.seats.iter().all(|seat| return seat.label.is_some());
    }

    /// The part of the screen it takes with the names around it.
    pub(super) fn room(&self) -> Rect
    {
        let ground = Rect::from_center_size(self.middle, Vec2::splat(self.reach * 2.0));
        let labels = self.seats.iter().filter_map(|seat| return seat.label.as_ref());
        return labels.fold(ground, |room, (plate, _)| return room.union(*plate));
    }

    pub(super) fn draw(&self, painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, marks: &Marks, held: Option<Held>)
    {
        let mut painter = painter.clone();
        painter.multiply_opacity(self.shown);
        let open = cubic_out(self.shown);
        let reach = egui::lerp(self.core..=self.reach, open);
        painter.circle_filled(pos2(self.middle.x, self.middle.y + 3.0), reach + 3.0, Color32::from_black_alpha(80));
        painter.circle(self.middle, reach, GROUND, Stroke::new(1.0_f32, PLATE_EDGE));
        for orbit in &self.orbits
        {
            painter.circle_stroke(self.middle, egui::lerp(self.core..=*orbit, open), Stroke::new(1.0_f32, PLATE_EDGE.gamma_multiply(0.8)));
        }
        marks.draw_mark(&painter, map, self.mark, self.middle);
        // cast: allow a ring has at most two dozen items
        let last = self.seats.len().saturating_sub(1).max(1) as f32;
        for (index, seat) in self.seats.iter().enumerate()
        {
            let Some(marker) = map.model.markers.get(seat.item) else
            {
                continue;
            };
            // cast: allow a ring has at most two dozen items
            let later = LAG * index as f32 / last;
            let part = cubic_out((self.shown * (1.0 + LAG) - later).clamp(0.0, 1.0));
            let near = painter.ctx().animate_bool(egui::Id::new(("map_ring_item", seat.item)), held == Some(Held::Item(seat.item)));
            let (at, radius) = (self.middle.lerp(seat.at, part), ICON * (0.5 + 0.5 * part) + HOVER_GROWTH * near);
            if let Some((plate, _)) = &seat.label
            {
                let end = pos2(if plate.center().x > self.middle.x { plate.left() } else { plate.right() }, plate.center().y);
                painter.line_segment([at, end], Stroke::new(1.0_f32, theme::mixed(PLATE_EDGE, Color32::WHITE, 0.2 + 0.6 * near).gamma_multiply(part)));
            }
            draw_marker(&painter, map, marker, at, radius);
            let is_selected = panel.selected.as_ref().is_some_and(|selected| return selected.is(marker));
            let ringed = if is_selected { 1.0 } else { near };
            if ringed > 0.0
            {
                painter.circle_stroke(at, radius + 3.5, Stroke::new(2.0_f32, Color32::WHITE.gamma_multiply(ringed)));
            }
            if let Some((plate, letters)) = &seat.label
            {
                let mut painter = painter.clone();
                painter.multiply_opacity(part);
                let edge = theme::mixed(PLATE_EDGE, Color32::WHITE, 0.75 * near);
                painter.rect(*plate, 5.0, GROUND, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
                let ink = if Standing::of(marker) == Standing::Open { PLATE_TEXT } else { theme::mixed(QUIET, PLATE_TEXT, near) };
                painter.galley(pos2(plate.left() + LABEL_EDGES.x, plate.top() + LABEL_EDGES.y), Arc::clone(letters), ink);
            }
        }
    }
}

fn has_ring(items: usize) -> bool
{
    return (2..=MOST_ITEMS).contains(&items);
}

/// The rings for so many items: how far each is from the middle, `least` or more, and
/// how many items stand on it.
fn orbits_for(items: usize, least: f32) -> Vec<(f32, usize)>
{
    // cast: allow a ring has at most two dozen items
    let around = |count: usize, least: f32| return (least.max(count as f32 * ICON_ROOM / TAU), count);
    if items <= MOST_IN_ONE
    {
        return vec![around(items, least)];
    }
    // cast: allow a ring has at most two dozen items
    let inner = (items as f32 * INNER_SHARE).round() as usize;
    let first = around(inner, least);
    return vec![first, around(items.saturating_sub(inner), first.0 + ICON_ROOM)];
}

/// Places evenly around the middle, from the top on with the clock.
fn places_on(radius: f32, count: usize) -> impl Iterator<Item = Vec2>
{
    return (0..count).map(move |index| {
        // cast: allow a ring has at most two dozen items
        let angle = (index as f32 / count.max(1) as f32 - 0.25) * TAU;
        return vec2(angle.cos() * radius, angle.sin() * radius);
    });
}

/// Where the middle goes for the whole ring to be on the map. `room` is what the
/// ring takes around it.
fn whole_within(canvas: Rect, middle: Pos2, room: Rect) -> Pos2
{
    let along = |at: f32, canvas: egui::Rangef, room: egui::Rangef| {
        let (first, last) = (canvas.min - room.min, canvas.max - room.max);
        return if first <= last { at.clamp(first, last) } else { (first + last) / 2.0 };
    };
    return pos2(along(middle.x, canvas.x_range(), room.x_range()), along(middle.y, canvas.y_range(), room.y_range()));
}

/// The names of the items. What all of them have in common is left out.
fn names(painter: &egui::Painter, map: &ShownMap, items: &[usize]) -> Vec<Arc<egui::Galley>>
{
    let names: Vec<&str> = items.iter().map(|item| return map.model.markers.get(*item).map_or("", |marker| return marker.item_name.as_str())).collect();
    let common = common_name(&names);
    let letters = |name: &&str| {
        let own = common.map_or(*name, |common| return own_part(name, common));
        let font = egui::FontId::proportional(theme::SMALL_SIZE);
        let mut words = egui::text::LayoutJob::simple_singleline(own.to_string(), font, Color32::PLACEHOLDER);
        words.wrap = egui::text::TextWrapping::truncate_at_width(WIDEST_LABEL);
        return painter.layout_job(words);
    };
    return names.iter().map(letters).collect();
}

fn plate_of(letters: &egui::Galley) -> Vec2
{
    return vec2(letters.size().x + LABEL_EDGES.x * 2.0, letters.size().y + LABEL_EDGES.y * 2.0);
}

/// Where names of these `sizes` stand, with the middle of the ring at zero: those of
/// the first half in a column to the right of its ground, the others to the left.
/// Each is as high as its icon, or as near to that as its neighbours let it.
fn label_plates(places: &[Vec2], sizes: &[Vec2], reach: f32) -> Vec<Rect>
{
    let half = sizes.len().div_ceil(2);
    let row = sizes.iter().map(|size| return size.y + BETWEEN_LABELS).fold(0.0, f32::max);
    let column = |places: Vec<f32>, side: f32, sizes: &[Vec2]| -> Vec<Rect> {
        let plates = spread(&places, row).into_iter().zip(sizes).map(|(height, size)| {
            // What reaches above or below the ring keeps to the side of it all the same.
            let edge = (reach * reach - height * height).max(0.0).sqrt().max(ICON);
            return Rect::from_center_size(pos2(side * (edge + FROM_RING + size.x / 2.0), height), *size);
        });
        return plates.collect();
    };
    let heights = |places: &[Vec2]| return places.iter().map(|place| return place.y).collect::<Vec<f32>>();
    let (Some((right, left)), Some((right_sizes, left_sizes))) = (places.split_at_checked(half), sizes.split_at_checked(half)) else
    {
        return Vec::new();
    };
    let mut plates = column(heights(right), 1.0, right_sizes);
    // The clock goes up on the left.
    let mut upwards = heights(left);
    upwards.truncate(left_sizes.len());
    upwards.reverse();
    let sizes: Vec<Vec2> = left_sizes.iter().rev().copied().collect();
    let mut others = column(upwards, -1.0, &sizes);
    others.reverse();
    plates.extend(others);
    return plates;
}

/// These heights, from the top down, moved as far apart as a `row`: the middle one
/// stays, and the others make way up and down from it.
fn spread(heights: &[f32], row: f32) -> Vec<f32>
{
    let (above, below) = heights.split_at(heights.len() / 2);
    let mut spread: Vec<f32> = Vec::with_capacity(heights.len());
    let mut last = below.first().copied().unwrap_or_default();
    for height in above.iter().rev()
    {
        last = height.min(last - row);
        spread.push(last);
    }
    spread.reverse();
    let mut last = f32::NEG_INFINITY;
    for height in below
    {
        last = height.max(last + row);
        spread.push(last);
    }
    return spread;
}

#[cfg(test)]
mod tests
{
    use super::*;

    const MARK: Hit = Hit::Marker(4);

    #[test]
    fn a_ring_opens_when_the_pointer_rests_and_closes_when_it_has_left()
    {
        let rest = Rest::default().next(10.0, Some(MARK), false);
        assert!(!rest.is_open && rest.mark == Some(MARK));
        assert!(rest.wakes_in(10.0).is_some_and(|wait| return wait.as_secs_f64() > 0.0), "nobody moves the pointer until then");
        assert!(!rest.next(10.0 + REST / 2.0, Some(MARK), false).is_open);
        let open = rest.next(10.0 + REST, Some(MARK), false);
        assert!(open.is_open);

        // On the ring the pointer is no longer on the mark.
        let held = open.next(12.0, None, true);
        assert!(held.is_open && held.left.is_none());
        let leaving = held.next(13.0, None, false);
        assert!(leaving.is_open, "a pointer that slips off comes back");
        assert!(leaving.next(13.0 + GRACE / 2.0, None, true).left.is_none());
        assert_eq!(leaving.next(13.0 + GRACE, None, false), Rest { since: 13.0 + GRACE, ..Rest::default() });
    }

    #[test]
    fn a_pointer_that_passes_over_marks_opens_none()
    {
        let mut rest = Rest::default();
        for step in 0..20_u8
        {
            rest = rest.next(f64::from(step) * REST * 0.8, Some(Hit::Marker(usize::from(step))), false);
            assert!(!rest.is_open);
        }
        assert_eq!(rest.next(100.0, None, false).wakes_in(100.0), None);
    }

    #[test]
    fn the_icons_of_a_ring_do_not_touch()
    {
        for items in 2..=MOST_ITEMS
        {
            let orbits = orbits_for(items, 40.0);
            let places: Vec<Vec2> = orbits.iter().flat_map(|(radius, count)| return places_on(*radius, *count)).collect();
            assert_eq!(places.len(), items);
            for (index, one) in places.iter().enumerate()
            {
                for other in places.iter().skip(index.saturating_add(1))
                {
                    let apart = pos2(one.x, one.y).distance(pos2(other.x, other.y));
                    assert!(apart > ICON * 2.0, "two of {items} are {apart} apart");
                }
            }
        }
    }

    #[test]
    fn a_ring_at_the_edge_of_the_map_is_whole()
    {
        let canvas = Rect::from_min_max(pos2(100.0, 50.0), pos2(900.0, 650.0));
        let room = Rect::from_min_max(pos2(-80.0, -80.0), pos2(200.0, 80.0));
        assert_eq!(whole_within(canvas, pos2(105.0, 640.0), room), pos2(180.0, 570.0));
        assert_eq!(whole_within(canvas, pos2(880.0, 300.0), room), pos2(700.0, 300.0), "with the names beside it");
        assert_eq!(whole_within(canvas, pos2(400.0, 300.0), room), pos2(400.0, 300.0));
        let high = Rect::from_min_max(pos2(-80.0, -350.0), pos2(80.0, 350.0));
        assert_eq!(whole_within(canvas, pos2(400.0, 60.0), high), pos2(400.0, 350.0), "the map is too low for it");
    }

    #[test]
    fn every_name_has_room_beside_the_ring_on_the_side_of_its_icon()
    {
        for items in 2..=MOST_IN_ONE
        {
            let orbits = orbits_for(items, 40.0);
            let reach = orbits.last().map_or(0.0, |(radius, _)| return *radius) + ICON + EDGE;
            let places: Vec<Vec2> = orbits.iter().flat_map(|(radius, count)| return places_on(*radius, *count)).collect();
            let sizes = vec![vec2(120.0, 20.0); items];
            let plates = label_plates(&places, &sizes, reach);
            assert_eq!(plates.len(), items);
            for (index, (plate, place)) in plates.iter().zip(&places).enumerate()
            {
                assert!(place.x.abs() < 1.0 || plate.center().x.signum() == place.x.signum(), "name {index} of {items} is on the wrong side");
                assert!(plates.iter().skip(index.saturating_add(1)).all(|other| return !other.intersects(*plate)), "name {index} of {items} is covered");
                assert!((plate.center().y - place.y).abs() < 45.0, "name {index} of {items} is far from its icon");
            }
        }
        assert!(label_plates(&[vec2(0.0, -40.0)], &[], 60.0).is_empty(), "a ring without names");
    }
}
