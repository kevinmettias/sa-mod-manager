//! How the names on the map move: a new one fades in, one that has no room any
//! more fades out, and one that goes out of the way glides there. With animations
//! turned off everything is where it belongs at once.

use eframe::egui::{self, Id, Pos2, Rect, Vec2, mutex::Mutex, pos2, vec2};
use std::collections::HashMap;
use std::sync::Arc;
use super::lettering::Words;
use super::name_room::{Found, Stand};

/// After so many seconds a name has gone two thirds of its way.
const GLIDE: f32 = 0.075;

/// How long a name takes to appear or to go, in seconds.
const FADE: f32 = 0.16;

/// From here on a name has arrived, in points.
const ARRIVED: f32 = 0.25;

/// A frame that took longer counts as this long, in seconds.
const LONGEST_STEP: f32 = 0.05;

/// One name on the map, or one that is about to go.
struct Moving
{
    words: Words,
    stand: Stand,
    /// Where the middle of its district is on the picture, from 0 to 1.
    home: Pos2,
    /// From the middle of its district to its left upper corner on the screen.
    offset: Vec2,
    opacity: f32,
    is_gliding: bool,
    /// Whether it had its place in the last frame.
    is_wanted: bool,
    /// Whether it has one in this frame.
    is_placed: bool,
}

/// What is kept from one frame to the next.
#[derive(Default)]
struct Kept
{
    /// Which map the names belong to, and when it was drawn last.
    map: usize,
    pass: u64,
    /// The forms of each name. A name that is written anew in another form fades
    /// from the one to the other.
    names: HashMap<String, Vec<Moving>>,
}

/// The names of one map, in one frame.
#[derive(Default)]
pub(super) struct NameMotion
{
    kept: Arc<Mutex<Kept>>,
    /// The part of its way that a name goes now, and of its colour that it gains
    /// or loses.
    glide: f32,
    fade: f32,
    /// Whether the map was not there before. Its names are then in place.
    is_first: bool,
}

/// A name that is still seen and has no place any more.
pub(super) struct Leaving
{
    pub(super) words: Words,
    pub(super) corner: Pos2,
    pub(super) opacity: f32,
}

impl NameMotion
{
    /// Names that stand still, for a map that does not move.
    pub(super) fn still() -> Self
    {
        return Self { glide: 1.0, fade: 1.0, is_first: true, ..Self::default() };
    }

    /// Follow the names of `map` under `id`.
    pub(super) fn follow(context: &egui::Context, id: Id, map: usize) -> Self
    {
        let kept: Arc<Mutex<Kept>> = context.data_mut(|data| return Arc::clone(data.get_temp_mut_or_default(id)));
        let pass = context.cumulative_pass_nr();
        let seconds = context.input(|input| return input.stable_dt).min(LONGEST_STEP);
        let is_first = {
            let mut kept = kept.lock();
            let is_first = kept.map != map || kept.pass.saturating_add(1) < pass;
            if is_first
            {
                kept.names.clear();
            }
            (kept.map, kept.pass) = (map, pass);
            is_first
        };
        let [glide, fade] = if context.style().animation_time <= 0.0 { [1.0, 1.0] } else { [1.0 - (-seconds / GLIDE).exp(), seconds / FADE] };
        return Self { kept, glide, fade, is_first };
    }

    /// Where the name stood in the last frame.
    pub(super) fn earlier(&self, name: &str) -> Option<Stand>
    {
        let kept = self.kept.lock();
        return kept.names.get(name)?.iter().find(|form| return form.is_wanted).map(|form| return form.stand);
    }

    /// Where a name that found its place is drawn now, and how visible it is.
    pub(super) fn step(&self, name: &str, home: Pos2, found: &Found, words: &Words) -> (Rect, f32)
    {
        let goal = vec2(found.area.left() - found.middle.x, found.area.top() - found.middle.y);
        let mut kept = self.kept.lock();
        if !kept.names.contains_key(name)
        {
            kept.names.insert(name.to_string(), Vec::new());
        }
        let Some(forms) = kept.names.get_mut(name) else
        {
            return (found.area, 1.0);
        };
        let place = forms.iter().position(|form| return form.stand.form == found.stand.form);
        let mut moving = match place
        {
            Some(place) => forms.swap_remove(place),
            None =>
            {
                let opacity = if self.is_first { 1.0 } else { 0.0 };
                Moving { words: words.clone(), stand: found.stand, home, offset: goal, opacity, is_gliding: false, is_wanted: false, is_placed: false }
            }
        };
        let left = vec2(goal.x - moving.offset.x, goal.y - moving.offset.y);
        moving.is_gliding = left.length() > ARRIVED;
        moving.offset = if moving.is_gliding { vec2(moving.offset.x + left.x * self.glide, moving.offset.y + left.y * self.glide) } else { goal };
        moving.opacity = (moving.opacity + self.fade).min(1.0);
        (moving.words, moving.stand, moving.home, moving.is_placed) = (words.clone(), found.stand, home, true);
        let corner = pos2(found.middle.x + moving.offset.x, found.middle.y + moving.offset.y);
        let drawn = (Rect::from_min_size(corner, words.size()), moving.opacity);
        forms.push(moving);
        return drawn;
    }

    /// The names that found no place in this frame, on their way out. Another frame is
    /// asked for as long as a name moves.
    pub(super) fn leave(self, context: &egui::Context, placed: Rect) -> Vec<Leaving>
    {
        let mut kept = self.kept.lock();
        let mut is_moving = false;
        let mut leaving = Vec::new();
        for form in kept.names.values_mut().flatten()
        {
            form.is_wanted = std::mem::take(&mut form.is_placed);
            if form.is_wanted
            {
                is_moving |= form.is_gliding || form.opacity < 1.0;
                continue;
            }
            form.opacity -= self.fade;
            if form.opacity > 0.0
            {
                is_moving = true;
                let middle = placed.lerp_inside(form.home.to_vec2());
                let corner = pos2(middle.x + form.offset.x, middle.y + form.offset.y);
                leaving.push(Leaving { words: form.words.clone(), corner, opacity: form.opacity });
            }
        }
        kept.names.retain(|_, forms| {
            forms.retain(|form| return form.is_wanted || form.opacity > 0.0);
            return !forms.is_empty();
        });
        if is_moving
        {
            context.request_repaint();
        }
        return leaving;
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use super::super::lettering::{NameChoice, draw_district_names};
    use super::super::name_room::Obstacles;
    use super::super::super::super::window::{DistrictLabel, MapLook};

    const SCREEN: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(800.0, 600.0) };

    /// One frame of a map with these marks on it: where the name of its town is
    /// written, how dense its letters are, and whether another frame was asked for.
    fn frame(context: &egui::Context, map: usize, marks: Vec<Rect>) -> (Option<(Pos2, u8)>, bool)
    {
        let towns = [DistrictLabel { name: "Town".to_string(), middle: pos2(0.5, 0.5), size: vec2(0.6, 0.6), is_region: true }];
        let input = egui::RawInput { screen_rect: Some(SCREEN), ..Default::default() };
        let output = context.run(input, |context| {
            let painter = egui::Painter::new(context.clone(), egui::LayerId::background(), SCREEN);
            let motion = NameMotion::follow(context, Id::new("names"), map);
            let obstacles = Obstacles { marks: marks.clone(), ..Obstacles::default() };
            draw_district_names(&painter, &towns, SCREEN, &obstacles, MapLook::CalmDark, (NameChoice::default(), motion));
        });
        // The letters themselves come last, over all of their halo.
        let written = output.shapes.iter().rev().find_map(|shape| {
            return if let egui::Shape::Text(text) = &shape.shape { Some((text.pos, text.fallback_color.a())) } else { None };
        });
        let is_moving = output.viewport_output.values().any(|viewport| return viewport.repaint_delay.is_zero());
        return (written, is_moving);
    }

    /// Frames until the names rest. The first ones of a window ask for another themselves.
    fn rest(context: &egui::Context, map: usize, marks: &[Rect]) -> Option<(Pos2, u8)>
    {
        for _ in 0..120
        {
            if let (written, false) = frame(context, map, marks.to_vec())
            {
                return written;
            }
        }
        panic!("the names never come to rest");
    }

    #[test]
    fn a_name_glides_out_of_the_way_and_comes_to_rest()
    {
        let context = egui::Context::default();
        let (first, _) = frame(&context, 1, Vec::new());
        let (start, density) = first.expect("a map opens with its names in place");
        assert_eq!(rest(&context, 1, &[]), first);
        let mark = [Rect::from_center_size(SCREEN.center(), vec2(24.0, 12.0))];
        let (on_its_way, is_moving) = frame(&context, 1, mark.to_vec());
        let (on_its_way, still_as_dense) = on_its_way.expect("it does not go");
        let (end, _) = rest(&context, 1, &mark).expect("it has found a place");
        assert!(is_moving && still_as_dense == density);
        assert!(start.distance(on_its_way) > 0.0 && start.distance(on_its_way) < start.distance(end), "{start:?} {on_its_way:?} {end:?}");
    }

    #[test]
    fn a_name_without_room_fades_and_is_gone()
    {
        let context = egui::Context::default();
        let (place, density) = rest(&context, 1, &[]).expect("there is room");
        let crowd = [SCREEN];
        let (fading, is_moving) = frame(&context, 1, crowd.to_vec());
        let (where_it_was, fainter) = fading.expect("it is still seen");
        assert!(is_moving && where_it_was == place && fainter < density);
        assert_eq!(rest(&context, 1, &crowd), None);
        let (coming, _) = frame(&context, 1, Vec::new());
        assert!(coming.is_some_and(|(_, faint)| return faint < density), "it fades in again");
        // The map of another game opens with its names in place.
        assert_eq!(frame(&context, 2, Vec::new()).0, Some((place, density)));
    }

    #[test]
    fn without_animations_a_name_is_at_its_place_at_once()
    {
        let context = egui::Context::default();
        context.all_styles_mut(|style| style.animation_time = 0.0);
        rest(&context, 1, &[]);
        let mark = [Rect::from_center_size(SCREEN.center(), vec2(24.0, 12.0))];
        let (moved, _) = frame(&context, 1, mark.to_vec());
        assert_eq!(rest(&context, 1, &mark), moved);
    }
}
