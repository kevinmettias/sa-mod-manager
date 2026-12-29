//! The small movements of the window: what is new fades in, and what gets another place or
//! size glides there. They are short, and there are none where Windows is set to show none:
//! the style has no time for them then.

use eframe::egui::{Context, Id};
use std::hash::Hash;

/// How long a page or an opened list takes to come, something takes to another place, and a
/// bar takes to another length, in seconds.
const COMING: f32 = 0.16;
pub(super) const GLIDING: f32 = 0.18;
pub(super) const GROWING: f32 = 0.55;

/// A picture that takes longer than this, in seconds, does not swallow the movement: the
/// first one of a page is often slow.
const MOST_AT_ONCE: f64 = 0.04;

/// The seconds of a movement that were seen.
#[derive(Clone, Copy)]
struct Seen
{
    passed: f64,
    at: f64,
}

impl Seen
{
    /// Over long ago.
    const OVER: Self = Self { passed: f64::INFINITY, at: 0.0 };

    fn begun(now: f64) -> Self
    {
        return Self { passed: 0.0, at: now };
    }

    fn on(self, now: f64) -> Self
    {
        return Self { passed: self.passed + (now - self.at).clamp(0.0, MOST_AT_ONCE), at: now };
    }

    /// How far a movement of so many seconds is: fast at first, and slower towards its end.
    fn part_of(self, long: f32) -> f32
    {
        if long <= 0.0
        {
            return 1.0;
        }
        // cast: allow a part of a second needs no more precision than f32
        let left = 1.0 - (self.passed as f32 / long).clamp(0.0, 1.0);
        return 1.0 - left * left * left;
    }
}

/// A value on its way.
#[derive(Clone, Copy)]
struct Way
{
    from: f32,
    to: f32,
    seen: Seen,
}

/// What stands at a place, how long it was seen, and in which pass it was drawn last.
#[derive(Clone, Copy)]
struct Shown
{
    what: Id,
    seen: Seen,
    pass: u64,
}

/// So many seconds, or none where nothing is to move.
pub(super) fn time_for(context: &Context, long: f32) -> f32
{
    return if context.style().animation_time > 0.0 { long } else { 0.0 };
}

/// The value on its way to `to`, in so many seconds from where it is. The first time it is
/// there at once.
pub(super) fn gliding(context: &Context, id: Id, to: f32, long: f32) -> f32
{
    let long = time_for(context, long);
    let now = context.input(|input| return input.time);
    let Some(way) = context.data(|data| return data.get_temp::<Way>(id)) else
    {
        context.data_mut(|data| data.insert_temp(id, Way { from: to, to, seen: Seen::OVER }));
        return to;
    };
    let seen = way.seen.on(now);
    let part = seen.part_of(long);
    let at = if part >= 1.0 { way.to } else { way.from + (way.to - way.from) * part };
    if (way.to - to).abs() > f32::EPSILON
    {
        context.data_mut(|data| data.insert_temp(id, Way { from: at, to, seen: Seen::begun(now) }));
        context.request_repaint();
        return if long > 0.0 { at } else { to };
    }
    if part < 1.0
    {
        context.data_mut(|data| data.insert_temp(id, Way { seen, ..way }));
        context.request_repaint();
    }
    return at;
}

/// How much is seen of `what` has just come to a place where something else stood, or
/// nothing. The first of all is there at once: the window does not begin with a movement.
pub(super) fn appearing(context: &Context, id: Id, what: impl Hash) -> f32
{
    let what = Id::new(what);
    let (now, pass) = (context.input(|input| return input.time), context.cumulative_pass_nr());
    let before = context.data(|data| return data.get_temp::<Shown>(id));
    let seen = match before
    {
        Some(shown) if shown.what == what && pass.saturating_sub(shown.pass) <= 1 => shown.seen.on(now),
        Some(_) => Seen::begun(now),
        None => Seen::OVER,
    };
    context.data_mut(|data| data.insert_temp(id, Shown { what, seen, pass }));
    let part = seen.part_of(time_for(context, COMING));
    if part < 1.0
    {
        context.request_repaint();
    }
    return part;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::RawInput;

    /// What `drawn` says in a frame at this time.
    fn at(context: &Context, time: f64, drawn: impl Fn(&Context) -> f32) -> f32
    {
        let mut said = 0.0;
        let _ = context.run(RawInput { time: Some(time), ..RawInput::default() }, |context| said = drawn(context));
        return said;
    }

    /// What it says at the end of this time, drawn sixty times a second.
    fn seen_until(context: &Context, [from, to]: [f64; 2], drawn: impl Fn(&Context) -> f32) -> f32
    {
        let mut time = from;
        while time + 1.0 / 60.0 < to
        {
            time += 1.0 / 60.0;
            at(context, time, &drawn);
        }
        return at(context, to, &drawn);
    }

    #[test]
    fn a_value_glides_to_another_one_and_arrives()
    {
        let context = Context::default();
        let id = Id::new("a bar");
        let to = |value: f32| return move |context: &Context| return gliding(context, id, value, 0.5);
        assert_eq!(at(&context, 1.0, to(0.2)), 0.2, "the first time it is there");
        assert_eq!(at(&context, 2.0, to(0.8)), 0.2, "it sets out from where it was");
        let half = seen_until(&context, [2.0, 2.25], to(0.8));
        assert!(half > 0.5 && half < 0.8, "more than half of the way in half of the time: {half}");
        let back = at(&context, 2.25, to(0.2));
        assert!((back - half).abs() < 0.001, "it turns round where it is: {back}");
        assert_eq!(seen_until(&context, [2.25, 2.8], to(0.2)), 0.2);
    }

    #[test]
    fn something_else_fades_in_and_so_does_what_comes_back()
    {
        let context = Context::default();
        let id = Id::new("the page");
        let page = |name: &'static str| return move |context: &Context| return appearing(context, id, name);
        assert_eq!(at(&context, 1.0, page("map")), 1.0, "the first page is there");
        assert_eq!(at(&context, 2.0, page("saves")), 0.0);
        let coming = at(&context, 2.4, page("saves"));
        assert!(coming > 0.1 && coming < 1.0, "a slow picture does not swallow it: {coming}");
        assert_eq!(seen_until(&context, [2.4, 3.0], page("saves")), 1.0);
        // Something was drawn in between, and this was not.
        let _ = at(&context, 3.1, |_| return 0.0);
        assert_eq!(at(&context, 3.2, page("saves")), 0.0, "it was closed and is opened again");
    }

    #[test]
    fn nothing_moves_where_windows_shows_no_animations()
    {
        let context = Context::default();
        context.all_styles_mut(|style| style.animation_time = 0.0);
        let id = Id::new("a bar");
        assert_eq!(at(&context, 1.0, |context| return gliding(context, id, 0.2, 0.5)), 0.2);
        assert_eq!(at(&context, 2.0, |context| return gliding(context, id, 0.8, 0.5)), 0.8);
        assert_eq!(at(&context, 3.0, |context| return appearing(context, id.with("page"), 1)), 1.0);
        assert_eq!(at(&context, 4.0, |context| return appearing(context, id.with("page"), 2)), 1.0);
    }
}
