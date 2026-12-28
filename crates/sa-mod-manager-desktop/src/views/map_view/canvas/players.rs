//! Where the player was when the game was saved. The dot lies over what is done and
//! under what is left to do: a ring around it is seen beside any marker.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::sync::Arc;
use super::super::lettering::{PLATE, PLATE_TEXT, covered_share};
use super::super::mark_motion::beat;
use super::super::person_names::name_places;
use super::super::super::super::theme;
use super::super::super::super::window::ShownMap;
use crate::capabilities::world_map::PlayerPlace;

/// Half the size of the dot, and how far out its ring is.
pub(in super::super) const PLAYER_MARK: f32 = 9.0;
const RING: f32 = 20.0;
const PLAYER_REACH: f32 = 4.0;
pub(in super::super) const PLAYER_COLOR: Color32 = Color32::from_rgb(40, 120, 235);

struct PlayerMark<'m>
{
    player: &'m PlayerPlace,
    point: Pos2,
    /// Where the name stands, in a game with several characters.
    name: Option<(Rect, Arc<egui::Galley>)>,
}

/// The characters of the player on the screen, the one who is played last: that
/// one lies over the others.
pub(in super::super) struct PlayerMarks<'m>
{
    marks: Vec<PlayerMark<'m>>,
}

impl<'m> PlayerMarks<'m>
{
    /// `covered` is what the other marks take: a name stands where it hides the
    /// least of them.
    pub(in super::super) fn lay_out(painter: &egui::Painter, map: &'m ShownMap, placed: Rect, covered: &[Rect]) -> Self
    {
        let dots: Vec<(&PlayerPlace, Pos2)> = map
            .model
            .players
            .iter()
            .rev()
            .filter_map(|player| return Some((player, placed.lerp_inside(map.place_of(player.world)?.to_vec2()))))
            .collect();
        let mut taken: Vec<Rect> = covered.to_vec();
        taken.extend(dots.iter().map(|(_, point)| return ring_around(*point)));
        let has_names = map.model.players.len() > 1;
        let mut marks = Vec::new();
        for (player, point) in dots
        {
            let name = player.name.as_deref().filter(|_| return has_names).and_then(|name| {
                let font = theme::strong_font(&painter.ctx().style(), theme::SMALL_SIZE);
                let letters = painter.layout_no_wrap(name.to_string(), font, PLATE_TEXT);
                let size = vec2(letters.size().x + 12.0, letters.size().y + 5.0);
                let place = freest(&name_places(point, RING - 4.0, size), &taken)?;
                return Some((place, letters));
            });
            taken.extend(name.iter().map(|(place, _)| return *place));
            marks.push(PlayerMark { player, point, name });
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

    /// Draw the dots. Returns what to say about the one under the pointer, and where.
    pub(in super::super) fn draw(&self, painter: &egui::Painter, pointer: Option<Pos2>) -> Option<(Pos2, String)>
    {
        let mut hinted = None;
        for PlayerMark { player, point, .. } in &self.marks
        {
            let point = *point;
            painter.circle_filled(point, RING, PLAYER_COLOR.gamma_multiply(0.24));
            let place = (player.name.as_deref(), player.world.map(f64::to_bits));
            if let Some(part) = beat(painter.ctx(), egui::Id::new("map_player_beat"), place)
            {
                painter.circle_filled(point, PLAYER_MARK * (1.0 + part * 3.2), PLAYER_COLOR.gamma_multiply(0.45 * (1.0 - part)));
            }
            painter.circle_stroke(point, RING, Stroke::new(4.0_f32, Color32::WHITE.gamma_multiply(0.85)));
            painter.circle_stroke(point, RING, Stroke::new(2.0_f32, PLAYER_COLOR));
            painter.circle_filled(pos2(point.x, point.y + 1.0), PLAYER_MARK + 2.0, Color32::from_black_alpha(110));
            let (fill, edge) = if player.is_played { (PLAYER_COLOR, Color32::WHITE) } else { (Color32::WHITE, PLAYER_COLOR) };
            painter.circle(point, PLAYER_MARK, fill, Stroke::new(3.0_f32, edge));
            if pointer.is_some_and(|pointer| return pointer.distance(point) <= PLAYER_MARK + PLAYER_REACH)
            {
                hinted = Some((point, player_text(player)));
            }
        }
        return hinted;
    }

    /// The names lie over the markers, so they are drawn after them.
    pub(in super::super) fn draw_names(self, painter: &egui::Painter)
    {
        for (place, letters) in self.marks.into_iter().filter_map(|mark| return mark.name)
        {
            painter.rect(place, 6.0, PLATE, Stroke::new(1.5_f32, PLAYER_COLOR), egui::StrokeKind::Inside);
            painter.galley(pos2(place.left() + 6.0, place.top() + 2.5), letters, PLATE_TEXT);
        }
    }
}

fn ring_around(point: Pos2) -> Rect
{
    return Rect::from_center_size(point, Vec2::splat((RING + 2.0) * 2.0));
}

/// The place that hides the least, and of equal ones the first.
fn freest(places: &[Rect], taken: &[Rect]) -> Option<Rect>
{
    return places.iter().copied().min_by(|one, other| return covered_share(*one, taken).total_cmp(&covered_share(*other, taken)));
}

/// Where the player is, in words: `Niko saved here, in Hove Beach`.
pub(in super::super) fn player_text(player: &PlayerPlace) -> String
{
    let area = player.area.as_ref().map(|area| return format!(", in {area}")).unwrap_or_default();
    if player.is_start
    {
        return format!("The game goes on from here{area}");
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

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_name_stands_where_it_hides_the_least()
    {
        let places = name_places(pos2(100.0, 100.0), 16.0, vec2(60.0, 18.0));
        let [below, above, right, _] = places;
        assert_eq!(freest(&places, &[]), Some(below));
        assert_eq!(freest(&places, &[below]), Some(above));
        assert_eq!(freest(&places, &[below, above.with_max_x(100.0)]), Some(right));
        // Where all are taken, it stands on the one with the most room.
        let taken = [below, above, right, Rect::from_min_max(pos2(0.0, 80.0), pos2(40.0, 120.0))];
        let least = freest(&places, &taken).expect("a place");
        assert!(least.right() < 100.0, "{least:?}");
    }
}
