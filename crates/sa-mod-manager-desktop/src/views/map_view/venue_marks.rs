//! Places that many items share, such as the shops, on the map. They are square, where the
//! mark of an item is round, and the bar at the foot says how much of what they have is done.
//! From afar they would only cover the marks, so they come with the zoom, or when they are
//! asked for.

use eframe::egui::{self, Pos2, Rect, Vec2, pos2, vec2};
use std::sync::Arc;
use super::category_spotlight::Spotlight;
use super::lettering::{PLATE, PLATE_TEXT};
use super::markers::{at_opacity, draw_count_of, look_of};
use super::super::state_marks::CategoryLook;
use super::name_room::{Obstacles, covered_share};
use super::person_names::name_places;
use super::super::progress_marks::share_of;
use super::super::state_marks::Standing;
use super::super::super::theme;
use super::super::super::window::{MapPanelState, MarkerKey, VenueKind, ShownMap};

/// From this zoom on those are seen that have something of the checklist, and from the
/// second on with their names.
const SHOWN_ZOOM: f32 = 2.4;
const NAMED_ZOOM: f32 = 4.2;

/// The same for the others, such as doors and weapons that lie about. There are many more
/// of them, and nothing is left to do there: they come later, are smaller and lie below.
const PLAIN_SHOWN_ZOOM: f32 = 4.0;
const PLAIN_NAMED_ZOOM: f32 = 8.5;
const PLAIN: f32 = 0.7;

/// Before there is room for their signs they are small squares in their colour, so that
/// what is to be done stands before them, and grow into signs from one zoom to the other.
const DOT: f32 = 7.0;
const DOT_REACH: f32 = 6.0;
const GROWS_FROM: f32 = 6.0;
const GROWN_AT: f32 = 7.5;

/// The side of the square against the radius of a mark, and that of the one whose card is
/// open.
const SIDE: f32 = 1.75;
const CHOSEN: f32 = 1.3;
const LEAST_SIDE: f32 = 9.0;
const REACH: f32 = 3.0;

/// Two of one kind that are nearer to each other than this part of their side are one mark.
const MERGED: f32 = 0.6;

/// How often those that lie on each other give way, and the gap that they leave.
const STEPS: usize = 12;

/// The same for the way aside from the marks of items, and how far it leads, of the side.
const ASIDE_STEPS: usize = 4;
const FARTHEST_ASIDE: f32 = 1.6;
const GAP: f32 = 2.0;

/// Of marks with the same name that are nearer to each other than this many of their sides
/// one has it: the door of a shop, the machine in it and the weapon beside it.
const SAME_NAME: f32 = 5.0;

/// The part of a name that may lie over the marks.
const MOST_UNDER_MARKS: f32 = 0.12;

/// How long the side of a plain one is at this zoom, whose sign has the side `whole`.
fn plain_side(zoom: f32, whole: f32) -> f32
{
    return egui::remap_clamp(zoom, GROWS_FROM..=GROWN_AT, DOT.min(whole)..=whole);
}

/// How much of a plain place is seen where the story does not let anybody go yet.
const SHUT_OFF: f32 = 0.45;

/// Whether nothing of the checklist is to be had at these places.
fn is_plain(chain: VenueKind<'_>) -> bool
{
    return chain.venue.goods.is_empty();
}

/// How the shops of a chain stand to the player: the best that can be said of anything
/// that is left there.
pub(super) fn standing_of(chain: VenueKind<'_>) -> Standing
{
    if is_plain(chain)
    {
        return Standing::Open;
    }
    let left: Vec<Standing> = chain.left().map(Standing::of).collect();
    let has = |standing: Standing| return left.contains(&standing);
    let best = [Standing::Open, Standing::Unknown, Standing::InVain, Standing::Later, Standing::Missed];
    return best.into_iter().find(|standing| return has(*standing)).unwrap_or(Standing::Done);
}

/// The colours of those that serve nothing begin this far from the first category, which
/// is about where a long checklist ends.
const FIRST_COLOR: usize = 24;

/// What they look like: the sign that the package gives them, or the look of the category
/// of what they serve.
pub(super) fn look_of_places<'m>(map: &'m ShownMap, chain: VenueKind<'m>) -> CategoryLook<'m>
{
    return match chain.places.spec.symbol.as_deref()
    {
        Some(symbol) => CategoryLook::new(FIRST_COLOR.saturating_add(chain.venue.kind), Some(symbol)),
        None => look_of(map, chain.category()),
    };
}

/// One shop on the screen.
pub(super) struct VenueSpot<'m>
{
    pub(super) chain: VenueKind<'m>,
    pub(super) index: usize,
    at: Pos2,
    /// How long a side of its square is.
    side: f32,
    /// Nothing of the checklist is to be had there.
    is_plain: bool,
    /// The story has not opened that part of the map yet.
    is_shut_off: bool,
    /// How many of its kind are at this spot.
    count: usize,
    /// Its card is open.
    is_chosen: bool,
    /// It, or another of its chain, was asked for by its name.
    is_asked: bool,
}

impl VenueSpot<'_>
{
    pub(super) fn key(&self) -> MarkerKey
    {
        return self.chain.key(self.index);
    }
}

struct VenueName
{
    spot: usize,
    plate: Rect,
    letters: Arc<egui::Galley>,
}

/// The shops that are seen.
pub(super) struct VenueMarks<'m>
{
    pub(super) spots: Vec<VenueSpot<'m>>,
    names: Vec<VenueName>,
    side: f32,
    zoom: f32,
}

impl<'m> VenueMarks<'m>
{
    pub(super) fn lay_out(canvas: Rect, panel: &MapPanelState, map: &'m ShownMap, (placed, zoom): (Rect, f32), radius: f32) -> Self
    {
        return Self::lay_out_where(canvas, panel, map, |place| return Some(placed.lerp_inside(place.to_vec2())), (zoom, radius));
    }

    /// The same where `on_screen` says at which point of the screen a place of the map is seen.
    pub(super) fn lay_out_where(canvas: Rect, panel: &MapPanelState, map: &'m ShownMap, on_screen: impl Fn(Pos2) -> Option<Pos2>, (zoom, radius): (f32, f32)) -> Self
    {
        let side = (radius * SIDE).max(LEAST_SIDE);
        let room = canvas.expand(side);
        let are_meant = panel.are_venues_asked_for(map);
        let selected = panel.selected_venue(map).map(|(chain, index)| return (chain.id(), index));
        let mut spots = Vec::new();
        // A door that leads to a shop is told by the mark of the shop.
        let mut sold_at: Vec<[f64; 2]> = Vec::new();
        let search = panel.search.trim();
        let words = (!search.is_empty()).then(|| return crate::capabilities::search_words::SearchWords::new(search));
        let (shops, others): (Vec<VenueKind<'_>>, Vec<VenueKind<'_>>) = map.venues().partition(|chain| return !is_plain(*chain));
        for chain in shops.into_iter().chain(others)
        {
            let is_plain = is_plain(chain);
            let from = if is_plain { PLAIN_SHOWN_ZOOM } else { SHOWN_ZOOM };
            let first = spots.len();
            let id = chain.id();
            let chosen = selected.as_ref().filter(|(selected, _)| return *selected == id).map(|(_, index)| return *index);
            let is_asked = chosen.is_some() || panel.pointed_category.as_ref() == Some(&id);
            if !is_asked && !((zoom >= from || are_meant) && panel.shows_venue_with(map, chain, words.as_ref()))
            {
                continue;
            }
            // Somebody who looks at the list of them sees their signs from afar as well.
            let its_side = match (is_plain && !is_asked, are_meant)
            {
                (false, _) => side,
                (true, true) => (side * PLAIN).max(LEAST_SIDE),
                (true, false) => plain_side(zoom, (side * PLAIN).max(LEAST_SIDE)),
            };
            for (index, world) in chain.worlds().enumerate().filter(|spot| return chosen == Some(spot.0) || panel.is_spot_shown_with(map, chain, *spot, words.as_ref()))
            {
                let at = map.place_of(world).and_then(&on_screen);
                let Some(at) = at.filter(|at| return room.contains(*at)) else
                {
                    continue;
                };
                let is_chosen = chosen == Some(index);
                if is_plain && !is_asked && sold_at.contains(&world)
                {
                    continue;
                }
                if !is_plain
                {
                    sold_at.push(world);
                }
                let mut of_kind = spots.iter_mut().skip(first);
                if let Some(same) = of_kind.find(|spot: &&mut VenueSpot<'_>| return apart(spot.at, at) < its_side * MERGED)
                {
                    same.count = same.count.saturating_add(1);
                    if is_chosen
                    {
                        (same.index, same.is_chosen, same.side) = (index, true, side * CHOSEN);
                    }
                    continue;
                }
                let side = if is_chosen { side * CHOSEN } else { its_side };
                let is_shut_off = is_plain && map.model.closed_at(world).is_some();
                spots.push(VenueSpot { chain, index, at, side, is_plain, is_shut_off, count: 1, is_chosen, is_asked });
            }
        }
        // What was asked for is found first, and is drawn last.
        spots.sort_by_key(|spot| return (spot.is_asked, spot.is_chosen, !spot.is_plain));
        give_way(&mut spots);
        return Self { spots, names: Vec::new(), side, zoom };
    }

    /// Step aside for the marks of items: a store that can be bought has one of its own, and
    /// it would hide what is sold there. None goes farther from its place than it is wide.
    pub(super) fn step_aside(&mut self, marks: &[Rect])
    {
        for spot in self.spots.iter_mut().filter(|spot| return !spot.is_asked)
        {
            let home = spot.at;
            for _ in 0..ASIDE_STEPS
            {
                let touches = |mark: &&Rect| return apart(mark.center(), spot.at) < (mark.width() + spot.side) / 2.0;
                let Some(mark) = marks.iter().filter(touches).min_by(|one, other| return apart(one.center(), spot.at).total_cmp(&apart(other.center(), spot.at))) else
                {
                    break;
                };
                let away = vec2(spot.at.x - mark.center().x, spot.at.y - mark.center().y);
                let reach = (mark.width() + spot.side) / 2.0 + 1.0;
                spot.at = if away.x.abs() >= away.y.abs()
                {
                    pos2(mark.center().x + if away.x < 0.0 { -reach } else { reach }, spot.at.y)
                }
                else
                {
                    pos2(spot.at.x, mark.center().y + if away.y < 0.0 { -reach } else { reach })
                };
            }
            if apart(home, spot.at) > spot.side * FARTHEST_ASIDE
            {
                spot.at = home;
            }
        }
        give_way(&mut self.spots);
    }

    /// What names stay clear of.
    pub(super) fn covered(&self) -> impl Iterator<Item = Rect>
    {
        let squares = self.spots.iter().map(|spot| return Rect::from_center_size(spot.at, Vec2::splat(spot.side)));
        return squares.chain(self.names.iter().map(|name| return name.plate));
    }

    /// Write the names for which there is room. Those that were asked for have theirs from
    /// afar too, and where nothing is left there is nothing to look for.
    pub(super) fn name_them(&mut self, painter: &egui::Painter, obstacles: &Obstacles)
    {
        let canvas = painter.clip_rect();
        let font = theme::strong_font(&painter.ctx().style(), theme::TINY_SIZE + 0.5);
        let mut taken = obstacles.plates.clone();
        taken.extend(self.spots.iter().map(|spot| return Rect::from_center_size(spot.at, Vec2::splat(spot.side))));
        let mut names = Vec::new();
        let is_near = |spot: &VenueSpot<'_>| return self.zoom >= if spot.is_plain { PLAIN_NAMED_ZOOM } else { NAMED_ZOOM };
        let is_named = |spot: &VenueSpot<'_>| return spot.is_asked || (is_near(spot) && standing_of(spot.chain) != Standing::Done);
        for (index, spot) in self.spots.iter().enumerate().rev().filter(|(_, spot)| return is_named(spot))
        {
            // One of several at a spot has the name of them all.
            let own_name = spot.chain.told_of(spot.index).0.filter(|_| return spot.count == 1);
            let letters = painter.layout_no_wrap(own_name.unwrap_or(spot.chain.name()).to_string(), font.clone(), PLATE_TEXT);
            let size = vec2(letters.size().x + 10.0, letters.size().y + 3.0);
            let is_said = names.iter().any(|name: &VenueName| {
                let is_near = self.spots.get(name.spot).is_some_and(|other| return apart(other.at, spot.at) < self.side * SAME_NAME);
                return is_near && name.letters.text() == letters.text();
            });
            if is_said && !spot.is_asked
            {
                continue;
            }
            let is_free = |plate: &Rect| {
                let is_seen = canvas.contains_rect(*plate) && !taken.iter().any(|other| return other.intersects(*plate));
                return is_seen && covered_share(*plate, &obstacles.marks) <= MOST_UNDER_MARKS;
            };
            if let Some(plate) = name_places(spot.at, spot.side / 2.0, size).into_iter().find(is_free)
            {
                taken.push(plate);
                names.push(VenueName { spot: index, plate, letters });
            }
        }
        self.names = names;
    }

    /// The shop under the pointer, the nearest of several, by its place among the `spots`.
    pub(super) fn at(&self, pointer: Pos2) -> Option<usize>
    {
        let near = self.spots.iter().enumerate().map(|(index, spot)| {
            return (apart(spot.at, pointer), index, spot.side / 2.0 + if spot.side < LEAST_SIDE { DOT_REACH } else { REACH });
        });
        let near = near.filter(|(away, _, reach)| return away <= reach);
        // Of two that lie on each other the last one is on top.
        let on_square = near.min_by(|one, other| return one.0.total_cmp(&other.0).then(other.1.cmp(&one.1))).map(|(_, index, _)| return index);
        return on_square.or_else(|| return self.names.iter().find(|name| return name.plate.contains(pointer)).map(|name| return name.spot));
    }

    /// Whether this one goes before a mark that lies at the same place.
    pub(super) fn is_first(&self, index: usize) -> bool
    {
        return self.spots.get(index).is_some_and(|spot| return spot.is_asked);
    }

    /// The square of one of them, for the card about it.
    pub(super) fn room_of(&self, index: usize) -> Option<Rect>
    {
        return self.spots.get(index).map(|spot| return Rect::from_center_size(spot.at, Vec2::splat(spot.side + 6.0)));
    }

    /// Those that were asked for lie on the marks, and the others under them.
    pub(super) fn draw(&self, painter: &egui::Painter, map: &ShownMap, (spotlight, pointed): (&Spotlight, Option<usize>), are_asked: bool)
    {
        let is_meant = |index: usize| return self.is_first(index) == are_asked;
        for (index, spot) in self.spots.iter().enumerate().filter(|(index, _)| return is_meant(*index))
        {
            let is_quiet = spot.is_shut_off && pointed != Some(index);
            let painter = at_opacity(painter, match (are_asked, is_quiet)
            {
                (true, _) => 1.0,
                (false, true) => spotlight.opacity(spotlight.on(&spot.chain.id())) * SHUT_OFF,
                (false, false) => spotlight.opacity(spotlight.on(&spot.chain.id())),
            });
            let goods = &spot.chain.venue.goods;
            let share = share_of(spot.chain.venue.done(), goods.len());
            // Under the pointer a small one shows what it is.
            let grown = match (pointed == Some(index), spot.is_plain)
            {
                (true, true) => (self.side * PLAIN / spot.side).max(1.14),
                (true, false) => 1.14,
                (false, _) => 1.0,
            };
            let side = spot.side * grown;
            let look = look_of_places(map, spot.chain);
            if spot.is_plain && !spot.is_chosen
            {
                look.paint_plain_venue(&painter, spot.at, side);
            }
            else
            {
                look.paint_venue(&painter, spot.at, side, standing_of(spot.chain), share);
            }
            // How many shops stand together matters where their names do. From afar it is
            // one figure more among those of what is left to do.
            let is_counted = self.zoom >= NAMED_ZOOM || spot.is_asked || spot.is_chosen || pointed == Some(index);
            if spot.count > 1 && side >= LEAST_SIDE && is_counted
            {
                draw_count_of(&painter, (spot.at, side * 0.62), spot.count);
            }
            if spot.is_chosen
            {
                let ring = Rect::from_center_size(spot.at, Vec2::splat(side + 9.0));
                painter.rect_stroke(ring, side * 0.36, egui::Stroke::new(2.5_f32, egui::Color32::WHITE), egui::StrokeKind::Middle);
            }
        }
        for name in self.names.iter().filter(|name| return is_meant(name.spot))
        {
            painter.rect_filled(name.plate, 5.0, PLATE.gamma_multiply(0.88));
            painter.galley(pos2(name.plate.left() + 5.0, name.plate.top() + 1.5), Arc::clone(&name.letters), PLATE_TEXT);
        }
    }
}

/// How far two squares of one size are from each other: from this side on they do not touch.
fn apart(one: Pos2, other: Pos2) -> f32
{
    return (one.x - other.x).abs().max((one.y - other.y).abs());
}

/// Move those that lie on each other apart, each by as little as it takes. The later one of
/// two at the very same spot goes to the right.
fn give_way(spots: &mut [VenueSpot<'_>])
{
    for _ in 0..STEPS
    {
        let mut has_moved = false;
        for later in 1..spots.len()
        {
            let (before, rest) = spots.split_at_mut(later);
            let Some(spot) = rest.first_mut() else
            {
                continue;
            };
            for other in before.iter_mut()
            {
                let away = vec2(spot.at.x - other.at.x, spot.at.y - other.at.y);
                let side = (spot.side + other.side) / 2.0 + GAP;
                if apart(other.at, spot.at) >= side
                {
                    continue;
                }
                // Along the side on which they are nearly free of each other already.
                let is_beside = away.x.abs() >= away.y.abs();
                let missing = (side - away.x.abs().max(away.y.abs()) + 0.1) / 2.0;
                let (along, push) = if is_beside { (away.x, vec2(missing, 0.0)) } else { (away.y, vec2(0.0, missing)) };
                let side = if along < 0.0 { -1.0 } else { 1.0 };
                spot.at = pos2(spot.at.x + push.x * side, spot.at.y + push.y * side);
                other.at = pos2(other.at.x - push.x * side, other.at.y - push.y * side);
                has_moved = true;
            }
        }
        if !has_moved
        {
            return;
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::{sample_doors, sample_venues};
    use crate::capabilities::world_map::MarkerState;

    const CANVAS: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(400.0, 400.0) };

    fn count(panel: &MapPanelState, map: &ShownMap, zoom: f32) -> usize
    {
        return VenueMarks::lay_out(CANVAS, panel, map, (CANVAS, zoom), 10.0).spots.len();
    }

    #[test]
    fn shops_come_with_the_zoom_or_when_they_are_asked_for()
    {
        let map = sample_venues();
        let mut panel = MapPanelState::default();
        assert_eq!((count(&panel, &map, 1.0), count(&panel, &map, SHOWN_ZOOM)), (0, 2));
        panel.look_at_venues(&map, "Hats");
        assert_eq!(count(&panel, &map, 1.0), 2, "the whole chain, with the one whose card is open");
        panel.selected = None;
        panel.pointed_category = map.venues().next().map(VenueKind::id);
        assert_eq!(count(&panel, &map, 1.0), 2, "the pointer is on them in the list");
        panel.pointed_category = None;
        panel.hidden_categories.extend(map.venues().map(VenueKind::id));
        assert_eq!(count(&panel, &map, SHOWN_ZOOM), 0);
    }

    #[test]
    fn plain_places_are_small_until_there_is_room_for_their_signs()
    {
        let map = sample_doors();
        let sides = |panel: &MapPanelState, zoom: f32| {
            let marks = VenueMarks::lay_out(CANVAS, panel, &map, (CANVAS, zoom), 14.0);
            return marks.spots.iter().filter(|spot| return spot.is_plain).map(|spot| return spot.side).fold(0.0, f32::max);
        };
        let panel = MapPanelState::default();
        let [far, between, near] = [PLAIN_SHOWN_ZOOM, 6.75, 9.0].map(|zoom| return sides(&panel, zoom));
        assert!((far - DOT).abs() < 0.01 && far < between && between < near, "{far} {between} {near}");
        assert!((near - 14.0 * SIDE * PLAIN).abs() < 0.01, "{near}");
    }

    #[test]
    fn a_shop_stands_as_the_best_of_what_is_left_there()
    {
        let mut map = sample_venues();
        let standing = |map: &ShownMap| return map.venues().next().map(standing_of);
        assert_eq!(standing(&map), Some(Standing::Open));
        for shop in &mut map.model.venues
        {
            shop.goods.iter_mut().for_each(|item| item.state = MarkerState::Done);
        }
        assert_eq!(standing(&map), Some(Standing::Done));
    }

    #[test]
    fn those_that_lie_on_each_other_give_way_and_two_of_a_kind_are_one()
    {
        let mut map = sample_venues();
        let panel = MapPanelState::default();
        let kinds = &mut Arc::get_mut(&mut map.model.landmarks).expect("nobody else has this map").useful_places;
        let mut shoes = kinds.first().expect("a kind").clone();
        shoes.spec.name = "Shoes".to_string();
        for (place, x) in shoes.places.iter_mut().zip([12.0, 12.5])
        {
            place.world = [x, 10.0];
        }
        kinds.push(shoes);
        let mut goods = map.model.venues.first().expect("what they sell").clone();
        goods.kind = 1;
        map.model.venues.push(goods);
        let marks = VenueMarks::lay_out(CANVAS, &panel, &map, (CANVAS, SHOWN_ZOOM), 10.0);
        let counts: Vec<(&str, usize)> = marks.spots.iter().map(|spot| return (spot.chain.name(), spot.count)).collect();
        assert_eq!(counts, [("Hats", 1), ("Hats", 1), ("Shoes", 2)]);
        for (index, spot) in marks.spots.iter().enumerate()
        {
            let nearest = marks.spots.iter().skip(index + 1).map(|other| return apart(spot.at, other.at)).fold(f32::INFINITY, f32::min);
            assert!(nearest >= spot.side, "{nearest} from the next one");
        }
    }

    #[test]
    fn a_name_that_stands_beside_already_is_not_written_again()
    {
        let mut map = sample_doors();
        let kinds = &mut Arc::get_mut(&mut map.model.landmarks).expect("nobody else has this map").useful_places;
        for (place, x) in kinds.iter_mut().flat_map(|kind| return &mut kind.places).zip([40.0, 60.0])
        {
            (place.world, place.name) = ([x, 50.0], Some("24-7".to_string()));
        }
        let context = egui::Context::default();
        let names = |zoom: f32| {
            let placed = Rect::from_min_size(Pos2::ZERO, CANVAS.size() * zoom);
            let mut count = 0;
            let _ = context.run(egui::RawInput::default(), |context| {
                let painter = context.debug_painter().with_clip_rect(placed);
                let mut marks = VenueMarks::lay_out(placed, &MapPanelState::default(), &map, (placed, PLAIN_NAMED_ZOOM), 10.0);
                marks.name_them(&painter, &Obstacles::default());
                count = marks.names.len();
            });
            return count;
        };
        assert_eq!([names(1.0), names(4.0)], [1, 2], "far apart each has its own");
    }

    #[test]
    fn a_shop_steps_aside_for_the_mark_of_the_store_itself()
    {
        let map = sample_venues();
        let mut marks = VenueMarks::lay_out(CANVAS, &MapPanelState::default(), &map, (CANVAS, SHOWN_ZOOM), 10.0);
        let places: Vec<Pos2> = marks.spots.iter().map(|spot| return spot.at).collect();
        let store = Rect::from_center_size(places.first().copied().expect("a shop"), Vec2::splat(20.0));
        marks.step_aside(&[store]);
        let now: Vec<Pos2> = marks.spots.iter().map(|spot| return spot.at).collect();
        let (first, side) = marks.spots.first().map(|spot| return (spot.at, spot.side)).expect("a shop");
        assert!(apart(store.center(), first) >= (20.0 + side) / 2.0, "it stands beside the store");
        assert_eq!(now.last(), places.last(), "the other one stays where it is");
    }

    #[test]
    fn the_pointer_finds_the_square_and_what_was_asked_for_lies_on_top()
    {
        let map = sample_venues();
        let mut panel = MapPanelState::default();
        panel.look_at_venues(&map, "Hats");
        let marks = VenueMarks::lay_out(CANVAS, &panel, &map, (CANVAS, SHOWN_ZOOM), 10.0);
        let spot = marks.spots.last().expect("the chosen one is drawn last");
        assert!(spot.is_chosen);
        let corner = pos2(spot.at.x + 10.0, spot.at.y + 10.0);
        let found = marks.at(corner).expect("the corner of the square belongs to it");
        assert!(marks.is_first(found));
        assert_eq!(marks.at(pos2(spot.at.x + 40.0, spot.at.y)), None);
    }
}
