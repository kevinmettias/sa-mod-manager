//! The place to go to next, on the map as in the list beside it: its mark stands outside of
//! every bubble and beside the player, in a ring of its own, and is named. So what the list
//! says is found on the map at once.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, TextFormat, pos2, vec2};
use std::sync::Arc;
use super::lettering::{PLATE, PLATE_TEXT};
use super::markers::{Hit, Marks, at_opacity};
use super::name_room::{Obstacles, covered_share};
use super::painted_sign::PaintedSign;
use super::person_names::name_places;
use super::super::compact_text::{fits_in, with_its_end};
use super::super::hint::Said;
use super::super::hints;
use super::super::super::theme;
use super::super::super::window::ShownMap;

/// The word before the name, and the ring: the blue of the player, whose next step it is.
pub(super) const NEXT_COLOR: Color32 = Color32::from_rgb(126, 180, 255);

const LONGEST: f32 = 200.0;
const EDGE: [f32; 2] = [7.0, 3.0];

/// So far from its mark the name can stand, with a line to it, and how much of itself it may
/// rather cover for each of these steps.
const ASIDE: [f32; 5] = [0.0, 24.0, 48.0, 76.0, 108.0];
const COST_OF_A_STEP: f32 = 0.07;

pub(super) struct NextTag
{
    /// The item in the model's list.
    item: usize,
    plate: Rect,
    letters: Arc<egui::Galley>,
    /// From the edge of the mark to the name, where that stands apart from it.
    line: Option<[Pos2; 2]>,
}

impl NextTag
{
    /// None where nothing is next, and where the name would lie over something else that is
    /// written: the ring shows the place then as well.
    pub(super) fn lay_out(painter: &egui::Painter, marks: &Marks, map: &ShownMap, obstacles: &Obstacles) -> Option<Self>
    {
        let (item, point, reach) = marks.next()?;
        let canvas = painter.clip_rect();
        let marker = map.model.markers.get(item).filter(|_| return canvas.contains(point))?;
        let font = theme::strong_font(&painter.ctx().style(), theme::SMALL_SIZE);
        let name = painter.fonts(|fonts| return with_its_end(&marker.item_name, fits_in(fonts, &font, LONGEST)));
        let mut words = egui::text::LayoutJob::default();
        words.append("Next", 0.0, TextFormat::simple(font.clone(), NEXT_COLOR));
        words.append(&name, 7.0, TextFormat::simple(font, PLATE_TEXT));
        let letters = painter.fonts(|fonts| return fonts.layout_job(words));
        let size = vec2(letters.size().x + EDGE[0] * 2.0, letters.size().y + EDGE[1] * 2.0);
        let is_free = |plate: &&Rect| return canvas.contains_rect(**plate) && !obstacles.plates.iter().any(|other| return other.intersects(**plate));
        let hides = |plate: &Rect| return covered_share(*plate, &obstacles.marks);
        // Beside the mark, or a little further away where that hides less of the others.
        let places = ASIDE.into_iter().zip(0_u8..).flat_map(|(aside, step)| {
            return name_places(point, reach + aside, size).map(|plate| return (plate, f32::from(step)));
        });
        let cost = |(plate, step): &(Rect, f32)| return hides(plate) + step * COST_OF_A_STEP;
        let (plate, step) = places.filter(|(plate, _)| return is_free(&plate)).min_by(|one, other| return cost(one).total_cmp(&cost(other)))?;
        let line = (step > 0.0).then(|| {
            let end = plate.clamp(point);
            let (across, down, far) = (end.x - point.x, end.y - point.y, point.distance(end).max(1.0));
            return [pos2(point.x + across / far * reach, point.y + down / far * reach), end];
        });
        return Some(Self { item, plate, letters, line });
    }

    pub(super) fn plate(&self) -> Rect
    {
        return self.plate;
    }

    /// The mark that is meant by a point on the name.
    pub(super) fn at(&self, pointer: Pos2, marks: &Marks) -> Option<Hit>
    {
        return self.plate.contains(pointer).then(|| return marks.mark_of(self.item)).flatten();
    }

    /// What the name stands for, while the pointer is on it and not on its mark.
    pub(super) fn sign_at(&self, map: &ShownMap, pointer: Pos2) -> Option<PaintedSign>
    {
        let marker = map.model.markers.get(self.item).filter(|_| return self.plate.contains(pointer))?;
        return Some(PaintedSign::new(self.plate, Said::from(&hints::map::NEXT_PLACE).named(format!("Next: {}", marker.item_name))));
    }

    pub(super) fn draw(&self, painter: &egui::Painter, seen: f32)
    {
        let painter = at_opacity(painter, seen);
        if let Some(line) = self.line
        {
            painter.line_segment(line, Stroke::new(3.5_f32, PLATE.gamma_multiply(0.8)));
            painter.line_segment(line, Stroke::new(1.5_f32, NEXT_COLOR));
        }
        painter.rect(self.plate, 6.0, PLATE.gamma_multiply(0.94), Stroke::new(1.0_f32, NEXT_COLOR.gamma_multiply(0.7)), egui::StrokeKind::Inside);
        painter.galley(pos2(self.plate.left() + EDGE[0], self.plate.top() + EDGE[1]), Arc::clone(&self.letters), PLATE_TEXT);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::{MapPanelState, MarkerKey, sample_map};
    use crate::capabilities::world_map::{MarkerState, PlayerPlace};

    const PICTURE: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1000.0, 1000.0) };

    /// A map whose player stands on the first place where something is left.
    fn map_with_a_player() -> (ShownMap, usize)
    {
        let mut map = sample_map();
        let next = map.model.markers.iter().position(|marker| return marker.state == MarkerState::Missing && marker.world.is_some()).expect("something is left");
        let world = map.model.markers.get(next).and_then(|marker| return marker.world).expect("a place");
        map.model.players = vec![PlayerPlace { name: None, world, area: None, is_start: false, is_home: false, is_played: true, is_live: false }];
        return (map, next);
    }

    fn tag_of(panel: &MapPanelState, map: &ShownMap, plates: &[Rect]) -> (Marks, Option<NextTag>)
    {
        let marks = Marks::lay_out(panel, map, PICTURE, 1.0);
        let mut tag = None;
        let _ = egui::Context::default().run(egui::RawInput { screen_rect: Some(PICTURE), ..Default::default() }, |context| {
            let painter = egui::Painter::new(context.clone(), egui::LayerId::background(), PICTURE);
            let obstacles = Obstacles { plates: plates.to_vec(), ..Obstacles::default() };
            tag = NextTag::lay_out(&painter, &marks, map, &obstacles);
        });
        return (marks, tag);
    }

    #[test]
    fn what_is_next_stands_beside_the_player_and_is_named()
    {
        let (map, next) = map_with_a_player();
        let (marks, tag) = tag_of(&MapPanelState::default(), &map, &[]);
        let (item, point, reach) = marks.next().expect("something is next");
        assert_eq!(item, next);
        let player = map.model.players.first().and_then(|player| return map.place_of(player.world)).expect("the player");
        assert!(point.distance(marks.on_screen(player)) > reach, "the dot of the player is seen beside it");
        assert!(marks.bubbles.iter().all(|bubble| return !bubble.items().any(|item| return item == next)), "it is in no bubble");
        let tag = tag.expect("its name");
        assert!(tag.at(tag.plate().center(), &marks).is_some() && tag.at(pos2(1.0, 1.0), &marks).is_none());
        assert!(tag.sign_at(&map, tag.plate().center()).is_some() && tag.sign_at(&map, point).is_none(), "the mark has a card of its own");
        let (_, moved) = tag_of(&MapPanelState::default(), &map, &[tag.plate()]);
        assert!(moved.is_none_or(|moved| return !moved.plate().intersects(tag.plate())), "it lies over nothing that is written");
    }

    #[test]
    fn nothing_is_next_without_a_player_and_the_selected_place_has_its_own_ring()
    {
        let (mut map, next) = map_with_a_player();
        let mut panel = MapPanelState::default();
        panel.selected = map.model.markers.get(next).map(MarkerKey::of);
        assert!(tag_of(&panel, &map, &[]).0.next().is_none());
        map.model.players.clear();
        assert!(tag_of(&MapPanelState::default(), &map, &[]).0.next().is_none());
    }
}
