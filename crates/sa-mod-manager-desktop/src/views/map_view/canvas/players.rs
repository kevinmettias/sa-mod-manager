//! Where the player was when the game was saved, or is while it runs, with the way they
//! face. The dot of a save lies over what is done and under what is left to do: a ring
//! around it is seen beside any marker. That of the running game lies over all of it.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::sync::Arc;
use super::super::lettering::{PLATE, PLATE_TEXT};
use super::super::name_room::covered_share;
use super::super::mark_motion::beat;
use super::super::painted_sign::PaintedSign;
use super::super::person_names::name_places;
use super::super::super::hint::Said;
use super::super::super::hints;
use super::super::super::super::theme;
use super::super::super::super::window::{LiveMark, ShownMap};
use crate::capabilities::world_map::PlayerPlace;

/// Half the size of the dot, and how far out its ring is.
pub(in super::super) const PLAYER_MARK: f32 = 9.0;
const RING: f32 = 20.0;
const PLAYER_REACH: f32 = 4.0;
pub(in super::super) const PLAYER_COLOR: Color32 = Color32::from_rgb(40, 120, 235);

/// How far the light reaches that shows where the player looks, how wide it is to each
/// side, and in how many parts it is drawn.
const BEAM: f32 = 54.0;
const BEAM_SIDE: f32 = 0.55;
const BEAM_PARTS: u8 = 12;

struct PlayerMark<'m>
{
    player: &'m PlayerPlace,
    point: Pos2,
    live: Option<LiveMark>,
    /// The way they face on the screen, one point long.
    facing: Option<Vec2>,
    /// Where the name stands, in a game with several characters.
    name: Option<(Rect, Arc<egui::Galley>)>,
}

/// The characters of the player on the screen, the one who is played last: that
/// one lies over the others.
pub(in super::super) struct PlayerMarks<'m>
{
    marks: Vec<PlayerMark<'m>>,
}

/// The dots alone, for what makes room for them.
pub(in super::super) fn dots_of_players((map, live): (&ShownMap, Option<LiveMark>), placed: Rect) -> Vec<Rect>
{
    let places = map.model.players.iter().filter_map(|player| return map.place_of(live.map_or(player.world, |live| return live.world)));
    return places.map(|place| return Rect::from_center_size(placed.lerp_inside(place.to_vec2()), Vec2::splat((PLAYER_MARK + 2.0) * 2.0))).collect();
}

impl<'m> PlayerMarks<'m>
{
    /// `covered` is what the other marks take: a name stands where it hides the
    /// least of them, and rather goes aside than over one of the `figures`. What lies
    /// `above` the map would hide the name itself.
    pub(in super::super) fn lay_out(painter: &egui::Painter, (map, live): (&'m ShownMap, Option<LiveMark>), placed: Rect, around: (&[Rect], &[Rect], &[Rect])) -> Self
    {
        return Self::lay_out_where(painter, (map, live), |world| return Some(placed.lerp_inside(map.place_of(world)?.to_vec2())), around);
    }

    /// The same where `on_screen` says at which point of the screen a place of the world is.
    pub(in super::super) fn lay_out_where(painter: &egui::Painter, (map, live): (&'m ShownMap, Option<LiveMark>), on_screen: impl Fn([f64; 2]) -> Option<Pos2>, (covered, figures, above): (&[Rect], &[Rect], &[Rect])) -> Self
    {
        let dots: Vec<(&PlayerPlace, Pos2)> = map
            .model
            .players
            .iter()
            .rev()
            .filter_map(|player| return Some((player, on_screen(live.map_or(player.world, |live| return live.world))?)))
            .collect();
        let mut letters_there: Vec<Rect> = figures.to_vec();
        let has_names = map.model.players.len() > 1;
        let mut marks = Vec::new();
        for &(player, point) in &dots
        {
            let name = player.name.as_deref().filter(|_| return has_names).and_then(|name| {
                let font = theme::strong_font(&painter.ctx().style(), theme::SMALL_SIZE);
                let letters = painter.layout_no_wrap(name.to_string(), font, PLATE_TEXT);
                let size = vec2(letters.size().x + 12.0, letters.size().y + 5.0);
                // Their own ring may lie under the name, that of another one may not.
                let rings = dots.iter().filter(|(_, other)| return *other != point).map(|(_, other)| return ring_around(*other));
                let room = Room { canvas: painter.clip_rect(), above, marks: covered.iter().copied().chain(rings).collect(), letters: &letters_there };
                let place = room.freest(places_around(point, size))?;
                return Some((place, letters));
            });
            letters_there.extend(name.iter().map(|(place, _)| return *place));
            let facing = live.and_then(|live| {
                let ([x, y], [across, along]) = (live.world, live.forward?);
                let ahead = on_screen([x + across * AHEAD, y + along * AHEAD])?;
                let way = vec2(ahead.x - point.x, ahead.y - point.y);
                return (way.length() > 0.0).then(|| return way.normalized());
            });
            marks.push(PlayerMark { player, point, live, facing, name });
        }
        return Self { marks };
    }

    /// What the names on the map leave free.
    pub(in super::super) fn covered(&self) -> impl Iterator<Item = Rect>
    {
        return self.marks.iter().flat_map(|mark| {
            return std::iter::once(ring_around(mark.point)).chain(mark.name.iter().map(|(place, _)| return *place));
        });
    }

    /// Draw the dots of those who saved, or of the one in the running game: that one lies
    /// over the markers, so that it is never lost among them. Returns what to say about the
    /// dot under the pointer, and where.
    pub(in super::super) fn draw(&self, painter: &egui::Painter, is_live: bool, pointer: Option<Pos2>) -> Option<(Pos2, String)>
    {
        let mut hinted = None;
        for PlayerMark { player, point, live, facing, .. } in self.marks.iter().filter(|mark| return mark.live.is_some() == is_live)
        {
            let point = *point;
            if let Some(facing) = facing
            {
                painter.add(beam(point, *facing));
            }
            painter.circle_filled(point, RING, PLAYER_COLOR.gamma_multiply(0.24));
            // One that moves would begin again with every step.
            let place = (player.name.as_deref(), live.is_some(), player.world.map(|side| return if live.is_some() { 0 } else { side.to_bits() }));
            if let Some(part) = beat(painter.ctx(), egui::Id::new("map_player_beat"), place)
            {
                painter.circle_filled(point, PLAYER_MARK * (1.0 + part * 3.2), PLAYER_COLOR.gamma_multiply(0.45 * (1.0 - part)));
            }
            painter.circle_stroke(point, RING, Stroke::new(4.0_f32, Color32::WHITE.gamma_multiply(0.85)));
            painter.circle_stroke(point, RING, Stroke::new(2.0_f32, PLAYER_COLOR));
            if let Some(facing) = facing
            {
                painter.add(pointer_on_ring(point, *facing));
            }
            painter.circle_filled(pos2(point.x, point.y + 1.0), PLAYER_MARK + 2.0, Color32::from_black_alpha(110));
            let (fill, edge) = if player.is_played { (PLAYER_COLOR, Color32::WHITE) } else { (Color32::WHITE, PLAYER_COLOR) };
            painter.circle(point, PLAYER_MARK, fill, Stroke::new(3.0_f32, edge));
            if pointer.is_some_and(|pointer| return pointer.distance(point) <= PLAYER_MARK + PLAYER_REACH)
            {
                let is_inside = live.is_some_and(|live| return live.is_inside);
                hinted = Some((point, if is_inside { inside_text(player) } else { player_text(player) }));
            }
        }
        return hinted;
    }

    /// What the dot or the name means that the pointer is on. A note over the dot says
    /// already who is there, so only that of a name does here.
    pub(in super::super) fn sign_at(&self, pointer: Pos2) -> Option<PaintedSign>
    {
        let named = |player: &PlayerPlace| {
            let said = Said::from(&hints::map::PLAYER);
            return if let Some(name) = &player.name { said.named(name.clone()) } else { said };
        };
        let on_dot = |mark: &&PlayerMark<'_>| return pointer.distance(mark.point) <= PLAYER_MARK + PLAYER_REACH;
        if let Some(mark) = self.marks.iter().rev().find(on_dot)
        {
            return Some(PaintedSign::new(ring_around(mark.point), named(mark.player)));
        }
        let mut names = self.marks.iter().rev().filter_map(|mark| return Some((mark.player, mark.name.as_ref()?.0)));
        let (player, place) = names.find(|(_, place)| return place.contains(pointer))?;
        return Some(PaintedSign::new(place, named(player).now(player_text(player))));
    }

    /// The names lie over the markers, so they are drawn after them.
    pub(in super::super) fn draw_names(&self, painter: &egui::Painter)
    {
        for (place, letters) in self.marks.iter().filter_map(|mark| return mark.name.as_ref())
        {
            painter.rect(*place, 6.0, PLATE, Stroke::new(1.5_f32, PLAYER_COLOR), egui::StrokeKind::Inside);
            painter.galley(pos2(place.left() + 6.0, place.top() + 2.5), Arc::clone(letters), PLATE_TEXT);
        }
    }
}

/// A step ahead in the world, to see where that is on the screen.
const AHEAD: f64 = 10.0;

/// The point so far away from another one in this direction.
fn beside(point: Pos2, way: Vec2, far: f32) -> Pos2
{
    return pos2(point.x + way.x * far, point.y + way.y * far);
}

/// The light before the player, which fades out.
fn beam(point: Pos2, facing: Vec2) -> egui::Shape
{
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(point, PLAYER_COLOR.gamma_multiply(0.75));
    for part in 0..=BEAM_PARTS
    {
        let side = egui::lerp(-BEAM_SIDE..=BEAM_SIDE, f32::from(part) / f32::from(BEAM_PARTS));
        let edge = Vec2::angled(facing.angle() + side);
        mesh.colored_vertex(beside(point, edge, BEAM), Color32::TRANSPARENT);
        if part > 0
        {
            mesh.add_triangle(0, u32::from(part), u32::from(part).saturating_add(1));
        }
    }
    return egui::Shape::mesh(mesh);
}

/// The arrow head on the ring, on the side the player faces.
fn pointer_on_ring(point: Pos2, facing: Vec2) -> egui::Shape
{
    let foot = beside(point, facing, RING - 1.0);
    let across = facing.rot90();
    let corners = vec![beside(foot, across, 7.0), beside(foot, facing, 10.0), beside(foot, across, -7.0)];
    return egui::Shape::convex_polygon(corners, PLAYER_COLOR, Stroke::new(1.5_f32, Color32::WHITE));
}

fn ring_around(point: Pos2) -> Rect
{
    return Rect::from_center_size(point, Vec2::splat((RING + 2.0) * 2.0));
}

/// How far out a name stands the first time, and where it is looked for after that.
const NEAR: f32 = RING - 4.0;
const FURTHER: f32 = RING + 14.0;
/// How far from the middle of the dot a name begins that lies over the ring.
const TUCKED: f32 = PLAYER_MARK + 5.0;

/// What it is worth to lie wholly over letters, against as much of a marker, and what one
/// step down the list of places is.
const OVER_LETTERS: f32 = 6.0;
const A_STEP: f32 = 0.01;

/// What lies where a name could stand.
struct Room<'n>
{
    canvas: Rect,
    /// The buttons and windows that lie over the map.
    above: &'n [Rect],
    marks: Vec<Rect>,
    /// The names of the players who have one already, and the figures of the bubbles.
    letters: &'n [Rect],
}

impl Room<'_>
{
    /// The place that hides the least, of equal ones the first, and none where the name
    /// would be cut off or lie under a button: then the player is as good as out of sight.
    fn freest(&self, places: impl Iterator<Item = Rect>) -> Option<Rect>
    {
        let whole = places.filter(|place| return self.canvas.contains_rect(*place) && !self.above.iter().any(|plate| return plate.intersects(*place)));
        let costs = whole.zip(std::iter::successors(Some(0.0), |step: &f32| return Some(step + A_STEP))).map(|(place, step)| {
            return (place, covered_share(place, &self.marks) + covered_share(place, self.letters) * OVER_LETTERS + step);
        });
        return costs.min_by(|(_, one), (_, other)| return one.total_cmp(other)).map(|(place, _)| return place);
    }
}

/// Where the name of a player can stand: on one of the four sides, at a corner between two
/// of them, beside the dot and over its ring, and then all around further out.
fn places_around(point: Pos2, size: Vec2) -> impl Iterator<Item = Rect>
{
    let at = move |way: Vec2| return Rect::from_center_size(pos2(point.x + way.x, point.y + way.y), size);
    let around = move |far: f32| {
        // At a corner the ring goes back, and the name with it.
        let (aside, along) = (far * 0.72 + size.x / 2.0, far * 0.72 + size.y / 2.0);
        let corners = [vec2(aside, -along), vec2(aside, along), vec2(-aside, -along), vec2(-aside, along)];
        return name_places(point, far, size).into_iter().chain(corners.map(at));
    };
    let tucked = TUCKED + size.x / 2.0;
    return around(NEAR).chain([at(vec2(tucked, 0.0)), at(vec2(-tucked, 0.0))]).chain(around(FURTHER));
}

/// Where the player is, in words: `Niko saved here, in Hove Beach`.
pub(in super::super) fn player_text(player: &PlayerPlace) -> String
{
    let area = player.area.as_ref().map(|area| return format!(", in {area}")).unwrap_or_default();
    if player.is_start
    {
        return format!("The game goes on from here{area}");
    }
    if player.is_live
    {
        return format!("You are here{area}");
    }
    let who = player.name.as_deref().unwrap_or("You");
    if player.is_home
    {
        return format!("{who} lives here{area}. The save does not say where {who} is now");
    }
    if !player.is_played
    {
        return format!("{who} was last here{area}");
    }
    return format!("{who} saved here{area}");
}

/// The same for a player who is in a house.
fn inside_text(player: &PlayerPlace) -> String
{
    let area = player.area.as_ref().map(|area| return format!(", in {area}")).unwrap_or_default();
    return format!("You went inside here{area}");
}

#[cfg(test)]
mod tests
{
    use super::*;

    const CANVAS: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(400.0, 300.0) };
    const SIZE: Vec2 = vec2(60.0, 18.0);

    fn room<'n>(marks: &[Rect], letters: &'n [Rect]) -> Room<'n>
    {
        return Room { canvas: CANVAS, above: &[], marks: marks.to_vec(), letters };
    }

    #[test]
    fn a_name_stands_where_it_hides_the_least()
    {
        let point = pos2(200.0, 150.0);
        let [below, above, right, left] = name_places(point, NEAR, SIZE);
        let stands = |room: &Room| return room.freest(places_around(point, SIZE)).expect("a place");
        assert_eq!(stands(&room(&[], &[])), below);
        assert_eq!(stands(&room(&[below], &[])), above);
        assert_eq!(stands(&room(&[below, above.with_max_x(200.0)], &[])), right);
        // With every side taken it stands at a corner, or further out.
        let sides = [below, above, right, left];
        let aside = stands(&room(&sides, &[]));
        assert!(covered_share(aside, &sides) < 0.2, "{aside:?}");
    }

    #[test]
    fn a_name_rather_covers_the_rim_of_a_bubble_than_its_figure()
    {
        // Every place lies as much over marks, and the first ones over a figure too.
        let point = pos2(200.0, 150.0);
        let [below, above, right, _] = name_places(point, NEAR, SIZE);
        let figures = [below, above].map(|place| return Rect::from_center_size(place.left_center(), Vec2::splat(20.0)));
        assert_eq!(room(&[CANVAS], &figures).freest(places_around(point, SIZE)), Some(right));
    }

    #[test]
    fn a_name_is_never_under_a_button()
    {
        let point = pos2(200.0, 150.0);
        let [below, ..] = name_places(point, NEAR, SIZE);
        let place = |above: &[Rect]| return Room { above, ..room(&[], &[]) }.freest(places_around(point, SIZE));
        let beside = place(&[below]).expect("there is room");
        assert!(!beside.intersects(below), "{beside:?}");
        assert_eq!(place(&[CANVAS]), None, "rather no name than half of one");
    }

    #[test]
    fn a_name_comes_close_to_the_dot_before_it_covers_a_marker()
    {
        // Markers on every side leave the width of the name between them and the dot, but not
        // that of the ring too.
        let point = pos2(200.0, 150.0);
        let free = Rect::from_center_size(point, vec2((TUCKED + SIZE.x + 1.0) * 2.0, 400.0));
        let marks = [Rect::from_min_max(pos2(0.0, 0.0), pos2(free.left(), 300.0)), Rect::from_min_max(pos2(free.right(), 0.0), pos2(400.0, 300.0))];
        let above_and_below = [pos2(200.0, 90.0), pos2(200.0, 210.0)].map(|middle| return Rect::from_center_size(middle, vec2(150.0, 88.0)));
        let marks: Vec<Rect> = marks.into_iter().chain(above_and_below).collect();
        let name = room(&marks, &[]).freest(places_around(point, SIZE)).expect("a place");
        assert!(covered_share(name, &marks) <= 0.0, "{name:?} covers a marker");
        assert!(!name.intersects(Rect::from_center_size(point, Vec2::splat((PLAYER_MARK + 2.0) * 2.0))), "{name:?} covers the dot");
    }

    #[test]
    fn two_names_do_not_lie_on_each_other_and_none_is_cut_off()
    {
        // Two who stand close to each other among many markers.
        let point = pos2(200.0, 150.0);
        let marks: Vec<Rect> = places_around(point, SIZE).map(|place| return Rect::from_center_size(place.center(), vec2(24.0, 18.0))).collect();
        let other = Rect::from_center_size(pos2(200.0, 185.0), vec2(120.0, 20.0));
        let name = room(&marks, &[other]).freest(places_around(point, SIZE)).expect("a place");
        assert!(!name.intersects(other), "{name:?}");

        for at in [pos2(2.0, 150.0), pos2(398.0, 2.0), pos2(200.0, 299.0), pos2(3.0, 297.0)]
        {
            let name = room(&[], &[]).freest(places_around(at, SIZE)).expect("who is in sight has a name");
            assert!(CANVAS.contains_rect(name), "{name:?} is cut off");
        }
        assert_eq!(room(&[], &[]).freest(places_around(pos2(-90.0, 150.0), SIZE)), None);
    }
}
