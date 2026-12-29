//! Where the card of a row in the list beside the map opens: over the map, as near to its
//! row as it can without lying on the place that it is about.

use eframe::egui::{self, Context, Id, Pos2, Rect, Vec2, pos2, vec2};
use super::name_room::covered_share;
use super::pointed::mark_room;
use super::route_line::pieces_of;
use super::super::fact_table::HINT_WIDTH;
use super::super::hint::{Explained, Said};
use super::super::super::window::ShownMap;
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::roads::Leg;

/// How far beside its row a card opens: past the scroll bar and the handle.
const BESIDE: f32 = 26.0;

/// How far it stays from the edge of the window, and from the mark it is about.
const FROM_EDGE: f32 = 10.0;
const FROM_MARK: f32 = 8.0;

/// What egui leaves between a card and what it belongs to.
const LEFT_BY_EGUI: f32 = 4.0;

/// How finely places for it are tried, up and down.
const STEP: f32 = 8.0;

/// What a card may be as long as nobody has seen it yet.
const LIKELY_HEIGHT: f32 = 120.0;

/// What covering something is worth in points of the way from its row: the place itself, a
/// piece of the way there, and all of the small map.
const PLACE: f32 = 5000.0;
const PIECE_OF_WAY: f32 = 14.0;
const SMALL_MAP: f32 = 260.0;

/// How the map was last drawn. The list comes before it, and needs to know where the
/// places are that its rows are about.
#[derive(Clone, Copy)]
pub(super) struct MapOnScreen
{
    pub(super) canvas: Rect,
    pub(super) placed: Rect,
    pub(super) small: Option<Rect>,
    /// How large the markers are.
    pub(super) radius: f32,
    pub(super) has_route: bool,
}

impl MapOnScreen
{
    fn id() -> Id
    {
        return Id::new("map_on_screen");
    }

    pub(super) fn remember(self, context: &Context)
    {
        let pass = context.cumulative_pass_nr();
        context.data_mut(|data| data.insert_temp(Self::id(), (pass, self)));
    }

    /// The map as it was drawn just now; none where there is a list without one.
    fn last(context: &Context) -> Option<Self>
    {
        let (pass, map) = context.data(|data| return data.get_temp::<(u64, Self)>(Self::id()))?;
        return (context.cumulative_pass_nr().saturating_sub(pass) <= 1).then_some(map);
    }

    /// What a card about `marker` should leave free, and how much each is worth.
    fn wanted_free(&self, map: &ShownMap, marker: &MapMarker, leg: Option<&Leg>) -> Vec<(Rect, f32)>
    {
        let place = map.place(marker).map(|place| return self.placed.lerp_inside(place.to_vec2()));
        let mark = place.map(|place| return (mark_room(self.canvas, self.has_route, place, self.radius).expand(FROM_MARK), PLACE));
        let way = leg.map(|leg| return pieces_of(self.canvas, map, leg, self.placed)).unwrap_or_default();
        let way = way.into_iter().map(|piece| return (piece, PIECE_OF_WAY));
        return mark.into_iter().chain(way).chain(self.small.map(|small| return (small, SMALL_MAP))).collect();
    }
}

/// What a row is about: its marker, and the way there on a route.
pub(super) type About<'a> = (&'a ShownMap, &'a MapMarker, Option<&'a Leg>);

/// Say more of a row in the list beside the map. This opens over the map: below the row it
/// would cover the ones that are looked at next.
pub(super) fn hint_beside(row: &egui::Response, about: Option<About<'_>>, add_contents: impl FnMut(&mut egui::Ui))
{
    over_the_map(row, about).explained_by(add_contents);
}

/// The same with the words of a hint, for a row that has no card of its own.
pub(super) fn said_beside<'a>(row: &egui::Response, about: Option<About<'_>>, said: impl Into<Said<'a>>)
{
    over_the_map(row, about).explained(said);
}

/// The row as it is, only that what is said about it opens over the map.
fn over_the_map(row: &egui::Response, about: Option<About<'_>>) -> egui::Response
{
    let mut beside = row.clone();
    let mut corner = pos2(row.rect.right() + BESIDE, row.rect.top() + LEFT_BY_EGUI);
    // Every row comes by here, and one of them has a card.
    let asked = about.filter(|_| return row.contains_pointer() || row.has_focus());
    if let Some(((map, marker, leg), seen)) = asked.zip(MapOnScreen::last(&row.ctx))
    {
        let size = egui::AreaState::load(&row.ctx, egui::popup::tooltip_id(row.id, 0)).and_then(|card| return card.size);
        let size = size.unwrap_or(vec2(HINT_WIDTH, LIKELY_HEIGHT));
        corner = free_corner(corner, size, row.ctx.screen_rect().shrink(FROM_EDGE), &seen.wanted_free(map, marker, leg));
    }
    beside.rect = Rect::from_min_size(pos2(corner.x, corner.y - LEFT_BY_EGUI), Vec2::ZERO);
    return beside;
}

/// The corner of a card of `size` that is near `wanted` and covers little of what should
/// stay free. It only moves up and down: at the edge of the list it is looked for.
fn free_corner(wanted: Pos2, size: Vec2, window: Rect, free: &[(Rect, f32)]) -> Pos2
{
    let lowest = (window.bottom() - size.y).max(window.top());
    let home = wanted.y.clamp(window.top(), lowest);
    let cost_of = |top: f32| {
        let card = Rect::from_min_size(pos2(wanted.x, top), size);
        let covered = free.iter().map(|(area, worth)| return covered_share(*area, &[card]).min(1.0).powf(COVERED_AT_ALL) * worth);
        return (top - home).abs() + covered.sum::<f32>();
    };
    let steps = std::iter::successors(Some(window.top()), |top| return Some(*top + STEP)).take_while(|top| return *top <= lowest);
    let best = steps.chain([home]).min_by(|one, other| return cost_of(*one).total_cmp(&cost_of(*other)));
    return pos2(wanted.x, best.unwrap_or(home));
}

/// A mark that is covered by a tenth is no longer whole: that weighs almost as much as all
/// of it.
const COVERED_AT_ALL: f32 = 0.3;

#[cfg(test)]
mod tests
{
    use super::*;

    const WINDOW: Rect = Rect { min: pos2(10.0, 10.0), max: pos2(990.0, 690.0) };
    const SIZE: Vec2 = vec2(300.0, 150.0);

    fn card(row: f32, free: &[(Rect, f32)]) -> Rect
    {
        let card = Rect::from_min_size(free_corner(pos2(200.0, row), SIZE, WINDOW, free), SIZE);
        assert!(WINDOW.expand(0.01).contains_rect(card), "{card:?} is cut off");
        return card;
    }

    fn near(left: f32, right: f32) -> bool
    {
        return (left - right).abs() < 0.01;
    }

    #[test]
    fn a_card_stands_beside_its_row_and_moves_away_from_the_place_it_is_about()
    {
        let mark = |x: f32, y: f32| return (Rect::from_center_size(pos2(x, y), vec2(40.0, 40.0)), PLACE);
        assert!(near(card(300.0, &[]).top(), 300.0));
        assert!(near(card(300.0, &[mark(700.0, 350.0)]).top(), 300.0), "that place is beside the card");
        assert!(near(card(680.0, &[]).bottom(), 690.0), "the last rows have a whole card too");

        let low = card(300.0, &[mark(300.0, 420.0)]);
        assert!(low.bottom() <= 400.0 && low.bottom() > 380.0, "just above the place, and no further: {low:?}");
        let high = card(300.0, &[mark(300.0, 320.0)]);
        assert!(high.top() >= 340.0 && high.top() < 360.0, "just below it: {high:?}");
    }

    #[test]
    fn the_way_there_is_left_free_where_the_card_need_not_go_far_for_it()
    {
        let way = |from: f32| {
            let pieces = (0_u8..12).map(|piece| return Rect::from_center_size(pos2(220.0 + f32::from(piece) * 8.0, from), vec2(8.0, 8.0)));
            return pieces.map(|piece| return (piece, PIECE_OF_WAY)).collect::<Vec<_>>();
        };
        let beside = card(300.0, &way(310.0));
        assert!(beside.top() >= 312.0 && beside.top() < 330.0, "{beside:?}");
        let place = (Rect::from_center_size(pos2(320.0, 330.0), vec2(40.0, 40.0)), PLACE);
        let all: Vec<_> = way(360.0).into_iter().chain([place]).collect();
        let card = card(300.0, &all);
        assert!(!card.intersects(place.0), "the place comes before the way: {card:?}");
    }
}
