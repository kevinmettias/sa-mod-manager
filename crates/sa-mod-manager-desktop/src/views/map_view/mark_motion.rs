//! How the marks move. A place that leaves a bubble comes out of it, a new one
//! grows in, and what was just chosen beats a few times and then rests. With
//! animations turned off everything is where it belongs at once.

use eframe::egui::{self, Id, Pos2, mutex::Mutex};
use std::collections::HashMap;
use std::sync::Arc;

/// How long a mark is on its way, in seconds.
const TRAVEL: f64 = 0.24;

/// How large a mark is when it starts to grow in.
const FIRST_SIZE: f32 = 0.45;

/// How long one beat takes, in seconds, and how many there are.
const BEAT: f64 = 1.15;
const BEATS: f64 = 3.0;

/// How long the way to the next stop takes to be drawn, in seconds.
const DRAWING: f64 = 0.8;

/// Where every item was drawn, on the picture from 0 to 1, by its place in the
/// model's list.
pub(super) type Homes = HashMap<usize, Pos2>;

/// What is kept from one frame to the next.
#[derive(Default)]
struct Kept
{
    /// Which map the items belong to.
    map: usize,
    homes: Arc<Homes>,
    from: Arc<Homes>,
    began: Option<f64>,
}

/// Where the marks come from, and how far they are on their way.
#[derive(Clone, Debug)]
pub(super) struct Travel
{
    from: Arc<Homes>,
    /// 1 when every mark has arrived.
    part: f32,
}

impl Default for Travel
{
    fn default() -> Self
    {
        return Self { from: Arc::default(), part: 1.0 };
    }
}

impl Travel
{
    /// Where the mark of `item` is now on its way to `home`, and how large and
    /// how visible it is, from 0 to 1.
    pub(super) fn now(&self, item: usize, home: Pos2) -> (Pos2, f32)
    {
        if self.part >= 1.0
        {
            return (home, 1.0);
        }
        return match self.from.get(&item)
        {
            Some(from) => (from.lerp(home, self.part), 1.0),
            None => (home, egui::lerp(FIRST_SIZE..=1.0, self.part)),
        };
    }

    /// Follow the marks of `map` to their `homes`. The first time a map is
    /// drawn its marks are there already.
    pub(super) fn follow(context: &egui::Context, map: usize, homes: Arc<Homes>) -> Self
    {
        if context.style().animation_time <= 0.0
        {
            return Self::default();
        }
        let kept: Arc<Mutex<Kept>> = context.data_mut(|data| return Arc::clone(data.get_temp_mut_or_default(Id::new("map_mark_homes"))));
        let mut kept = kept.lock();
        let now = context.input(|input| return input.time);
        if kept.map != map
        {
            *kept = Kept { map, homes, ..Kept::default() };
            return Self::default();
        }
        if !Arc::ptr_eq(&kept.homes, &homes) && kept.homes != homes
        {
            let earlier = kept.travel(now);
            let shown = kept.homes.iter().map(|(item, home)| return (*item, earlier.now(*item, *home).0)).collect();
            kept.from = Arc::new(shown);
            kept.homes = homes;
            kept.began = Some(now);
        }
        let travel = kept.travel(now);
        if travel.part < 1.0
        {
            context.request_repaint();
        }
        else
        {
            kept.began = None;
        }
        return travel;
    }
}

impl Kept
{
    fn travel(&self, now: f64) -> Travel
    {
        let Some(began) = self.began else
        {
            return Travel::default();
        };
        // cast: allow a share between 0 and 1
        let part = ((now - began) / TRAVEL).clamp(0.0, 1.0) as f32;
        return Travel { from: Arc::clone(&self.from), part: 1.0 - (1.0 - part).powi(3) };
    }
}

/// How long `subject` has been the one under `id`, in seconds.
fn seconds_of(context: &egui::Context, id: Id, subject: impl std::hash::Hash) -> f64
{
    let now = context.input(|input| return input.time);
    let subject = Id::new(subject);
    let began = context.data_mut(|data| {
        let kept = data.get_temp_mut_or_insert_with(id, || return (subject, now));
        if kept.0 != subject
        {
            *kept = (subject, now);
        }
        return kept.1;
    });
    return now - began;
}

/// How much of a line that is new under `id` has been drawn, from 0 to 1.
pub(super) fn drawn_part(context: &egui::Context, id: Id, subject: impl std::hash::Hash) -> f32
{
    if context.style().animation_time <= 0.0
    {
        return 1.0;
    }
    let part = (seconds_of(context, id, subject) / DRAWING).clamp(0.0, 1.0);
    if part < 1.0
    {
        context.request_repaint();
    }
    // cast: allow a share between 0 and 1
    return 1.0 - (1.0 - part as f32).powi(3);
}

/// How far the current beat of `subject` is, from 0 to 1. A subject that is new
/// under `id` beats a few times; after that there is nothing to draw, and the
/// window rests.
pub(super) fn beat(context: &egui::Context, id: Id, subject: impl std::hash::Hash) -> Option<f32>
{
    if context.style().animation_time <= 0.0
    {
        return None;
    }
    let beats = seconds_of(context, id, subject) / BEAT;
    if beats >= BEATS
    {
        return None;
    }
    context.request_repaint();
    // cast: allow a share between 0 and 1
    return Some(beats.fract() as f32);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::pos2;

    /// One frame at `time`, in which the items have these homes.
    fn frame(context: &egui::Context, time: f64, map: usize, homes: &[(usize, Pos2)]) -> Travel
    {
        let mut travel = Travel::default();
        let input = egui::RawInput { time: Some(time), ..Default::default() };
        let _ = context.run(input, |context| travel = Travel::follow(context, map, Arc::new(homes.iter().copied().collect())));
        return travel;
    }

    #[test]
    fn a_place_comes_out_of_its_bubble_and_a_new_one_grows_in()
    {
        let context = egui::Context::default();
        let (bubble, home) = (pos2(0.5, 0.5), pos2(0.7, 0.5));
        assert_eq!(frame(&context, 1.0, 1, &[(4, bubble)]).now(4, bubble), (bubble, 1.0), "a map opens with its marks in place");
        let begun = frame(&context, 2.0, 1, &[(4, home), (9, home)]);
        assert_eq!(begun.now(4, home), (bubble, 1.0));
        assert_eq!(begun.now(9, home), (home, FIRST_SIZE));
        let halfway = frame(&context, 2.1, 1, &[(4, home), (9, home)]).now(4, home).0;
        assert!(halfway.x > bubble.x && halfway.x < home.x);
        assert_eq!(frame(&context, 3.0, 1, &[(4, home), (9, home)]).now(4, home), (home, 1.0));
        let other = frame(&context, 4.0, 2, &[(4, bubble)]);
        assert_eq!(other.now(4, bubble), (bubble, 1.0), "nothing moves from one game's map to another's");
    }

    #[test]
    fn what_is_chosen_beats_and_then_rests()
    {
        let context = egui::Context::default();
        let beat_at = |time: f64, subject: &str| {
            let mut told = None;
            let input = egui::RawInput { time: Some(time), ..Default::default() };
            let _ = context.run(input, |context| told = beat(context, Id::new("chosen"), subject));
            return told;
        };
        assert_eq!(beat_at(1.0, "a tag"), Some(0.0));
        assert!(beat_at(1.5, "a tag").is_some_and(|part| return part > 0.3 && part < 0.6));
        assert_eq!(beat_at(9.0, "a tag"), None);
        assert_eq!(beat_at(9.1, "a jump"), Some(0.0));
    }

    #[test]
    fn without_animations_nothing_is_on_its_way()
    {
        let context = egui::Context::default();
        context.all_styles_mut(|style| style.animation_time = 0.0);
        frame(&context, 1.0, 1, &[(4, pos2(0.5, 0.5))]);
        assert_eq!(frame(&context, 2.0, 1, &[(4, pos2(0.7, 0.5))]).now(4, pos2(0.7, 0.5)), (pos2(0.7, 0.5), 1.0));
    }
}
