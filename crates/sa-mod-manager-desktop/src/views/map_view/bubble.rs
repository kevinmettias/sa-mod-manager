//! How a bubble looks: the number of items that are left there, in a ring that says
//! at a glance how much is done and what most of the rest is.

use std::sync::Arc;
use eframe::egui::{self, Color32, Pos2, Stroke, pos2};
use super::markers::{Bubble, CategoryShare, HOVER_GROWTH, PLATE, PLATE_TEXT, Spot, bubble_radius, shares_of};
use super::super::icons::arc;
use super::super::progress_marks::share_of;
use super::super::state_marks::{category_color, state_color};
use super::super::super::theme;
use super::super::super::window::ShownMap;
use crate::capabilities::world_map::MarkerState;

/// How far the colours go towards the plate where all of it has to wait.
const WAITING: f32 = 0.5;
const RING: f32 = 3.5;

/// How a bubble looks in which all has to wait, as long as nobody asks for it: how strong
/// its plate is, and the thin line that stands for its ring.
const ASLEEP: f32 = 0.82;
const LINE: f32 = 1.5;
const LINE_COLOR: Color32 = Color32::from_rgb(150, 160, 178);
/// The gap between two colours of a ring, in turns.
const RING_GAP: f32 = 0.014;

/// So many categories have their colour in a ring, those with the most left. With
/// more of them nobody could tell what a bubble holds.
const MOST_COLORS: usize = 3;
/// One with a smaller part of the ring than this has none either.
const LEAST_PART: f32 = 0.08;
/// The rest of the categories together.
const OTHERS: Color32 = Color32::from_rgb(112, 124, 145);

/// The bubble of the legend: so many categories, and how large it is beside the words.
const SAMPLE_CATEGORIES: usize = 5;
const SAMPLE_SIZE: f32 = 0.7;

/// One colour of a ring, and how much of the ring it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RingPart
{
    share: f32,
    color: Color32,
}

/// The ring of what a bubble holds, from the top on: what is done, then the categories
/// with the most left, then all others in one. A colour is dull where nothing of it
/// can be done now, as on the single marks.
fn ring_of(shares: &[CategoryShare]) -> Vec<RingPart>
{
    let all: usize = shares.iter().map(|share| return share.tally.total).sum();
    let done: usize = shares.iter().map(|share| return share.tally.total.saturating_sub(share.tally.left())).sum();
    let ink = |color: Color32, is_awake: bool| return if is_awake { color } else { theme::mixed(color, PLATE, WAITING) };
    let left = || return shares.iter().filter(|share| return share.tally.left() > 0);
    let is_awake = done == all || left().any(|share| return share.now > 0);
    let mut ring = vec![RingPart { share: share_of(done, all), color: ink(state_color(MarkerState::Done), is_awake) }];
    let is_large = |place: usize, share: &CategoryShare| return place == 0 || (place < MOST_COLORS && share_of(share.tally.left(), all) >= LEAST_PART);
    // They come with the largest first, so all after a small one are small.
    let named = left().enumerate().take_while(|(place, share)| return is_large(*place, share)).count();
    // One alone needs no colour that stands for several.
    let named = if left().count() == named.saturating_add(1) { named.saturating_add(1) } else { named };
    ring.extend(left().take(named).map(|share| {
        return RingPart { share: share_of(share.tally.left(), all), color: ink(category_color(share.index), share.now > 0) };
    }));
    let others: usize = left().skip(named).map(|share| return share.tally.left()).sum();
    ring.push(RingPart { share: share_of(others, all), color: ink(OTHERS, left().skip(named).any(|share| return share.now > 0)) });
    ring.retain(|part| return part.share > 0.0);
    return ring;
}

/// `near` says how far the pointer has woken it, `grown` how far it has grown in.
pub(super) fn draw_bubble(painter: &egui::Painter, map: &ShownMap, bubble: &Bubble, point: Pos2, [near, grown]: [f32; 2])
{
    let radius = bubble_radius(bubble) * grown + HOVER_GROWTH * near;
    let shares = shares_of(map, bubble);
    let open: usize = shares.iter().map(|share| return share.tally.left()).sum();
    let has_now = shares.iter().any(|share| return share.now > 0) || open == 0;
    let dull = if has_now { 0.0 } else { WAITING };
    // Dark on a light map is loud, so what has to wait lets the map through.
    let awake = if bubble.is_waiting() { near } else { 1.0 };
    painter.circle_filled(pos2(point.x, point.y + 1.5), radius + 2.0, Color32::from_black_alpha(100).gamma_multiply(awake));
    painter.circle_filled(point, radius, PLATE.gamma_multiply(egui::lerp(ASLEEP..=1.0, awake)));
    if awake < 1.0
    {
        painter.circle_stroke(point, radius - LINE / 2.0, Stroke::new(LINE, LINE_COLOR.gamma_multiply(1.0 - awake)));
    }
    let ring = ring_of(&shares);
    let gap = if ring.len() > 1 { RING_GAP } else { 0.0 };
    let mut from = -0.25;
    for part in ring
    {
        let to = from + part.share;
        let (first, last) = (from + gap / 2.0, to - gap / 2.0);
        if last > first
        {
            painter.add(egui::Shape::line(arc(point, radius - RING / 2.0, first, last), Stroke::new(RING, part.color.gamma_multiply(awake))));
        }
        from = to;
    }
    let font = theme::strong_font(&painter.ctx().style(), radius * 0.78);
    painter.text(point, egui::Align2::CENTER_CENTER, open, font, theme::mixed(PLATE_TEXT, PLATE, dull * 0.36));
    if near > 0.0
    {
        painter.circle_stroke(point, radius + 2.5, Stroke::new(1.5_f32, Color32::WHITE.gamma_multiply(near)));
    }
}

/// A bubble as a sample: what is left of the first categories of the map, or one in which
/// all of it has to wait.
pub(super) fn draw_sample_bubble(painter: &egui::Painter, map: &ShownMap, at: Pos2, is_waiting: bool)
{
    let mut spots: Vec<Spot> = Vec::new();
    let mut categories: Vec<&str> = Vec::new();
    let all = || return map.model.markers.iter().enumerate();
    for (index, marker) in all().filter(|(_, marker)| return marker.can_be_done_now()).chain(all())
    {
        if categories.len() < SAMPLE_CATEGORIES && !categories.contains(&marker.category.as_str())
        {
            categories.push(&marker.category);
            spots.push(Spot::sample(at, index, is_waiting));
        }
    }
    draw_bubble(painter, map, &Bubble { middle: at, spots: Arc::new(spots) }, at, [0.0, SAMPLE_SIZE]);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::world_map::tally::Tally;

    fn share(index: usize, done: usize, left: usize, now: usize) -> CategoryShare
    {
        let tally = Tally { total: done.saturating_add(left), done, ..Tally::default() };
        return CategoryShare { index, id: index.to_string(), tally, now };
    }

    fn colors_of(shares: &[CategoryShare]) -> Vec<Color32>
    {
        return ring_of(shares).iter().map(|part| return part.color).collect();
    }

    #[test]
    fn a_ring_has_few_colours_and_is_full()
    {
        let shares: Vec<CategoryShare> = (0..9).map(|index| return share(index, 1, 10_usize.saturating_sub(index), 1)).collect();
        let ring = ring_of(&shares);
        assert_eq!(ring.len(), 5, "what is done, three categories, and the others: {ring:?}");
        assert!((ring.iter().map(|part| return part.share).sum::<f32>() - 1.0).abs() < 0.001);
        assert_eq!(ring.first().map(|part| return part.color), Some(state_color(MarkerState::Done)));
        assert_eq!(ring.last().map(|part| return part.color), Some(OTHERS));
    }

    #[test]
    fn a_small_part_goes_to_the_others_unless_it_is_alone()
    {
        let several = [share(0, 0, 40, 1), share(1, 0, 2, 1), share(2, 0, 1, 1)];
        assert_eq!(colors_of(&several), [category_color(0), OTHERS]);
        let alone = [share(0, 0, 40, 1), share(1, 0, 2, 1)];
        assert_eq!(colors_of(&alone), [category_color(0), category_color(1)]);
    }

    #[test]
    fn what_has_to_wait_is_dull()
    {
        let dull = |color: Color32| return theme::mixed(color, PLATE, WAITING);
        assert_eq!(colors_of(&[share(0, 0, 4, 0), share(1, 0, 3, 2)]), [dull(category_color(0)), category_color(1)]);
        assert_eq!(colors_of(&[share(0, 2, 4, 0)]), [dull(state_color(MarkerState::Done)), dull(category_color(0))]);
        assert_eq!(colors_of(&[share(0, 6, 0, 0)]), [state_color(MarkerState::Done)], "all of it is done");
    }
}
