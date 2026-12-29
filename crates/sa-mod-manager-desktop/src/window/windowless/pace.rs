//! How long a frame takes while somebody moves the page about: at rest, dragged with the
//! mouse, and zoomed with the wheel. A frame has 16 ms on a screen that shows sixty of them
//! a second, and 7 ms on one that shows 144.

use std::fmt::Write as _;
use std::time::{Duration, Instant};
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, Vec2, pos2, vec2};

/// What is done to the page while it is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Motion
{
    Rest,
    Drag,
    Zoom,
}

impl Motion
{
    pub(super) const ALL: [Self; 3] = [Self::Rest, Self::Drag, Self::Zoom];

    fn name(self) -> &'static str
    {
        return match self
        {
            Self::Rest => "at rest",
            Self::Drag => "dragged",
            Self::Zoom => "zoomed",
        };
    }

    /// What the mouse does in a frame. The pointer stands on the right part of the page,
    /// where a map is, and comes back to where it began.
    pub(super) fn events(self, [width, height]: [f32; 2], frame: u32, of: u32) -> Vec<Event>
    {
        let middle = pos2(width * 0.66, height * 0.52);
        let button = |pos: Pos2, pressed: bool| return Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        // cast: allow a count of frames is small
        let part = frame as f32 / of.max(1) as f32;
        return match self
        {
            Self::Rest => vec![Event::PointerGone],
            Self::Drag =>
            {
                let (sine, cosine) = (part * std::f32::consts::TAU).sin_cos();
                let reach: Vec2 = vec2(width * 0.12, height * 0.16);
                let at = pos2(middle.x + (cosine - 1.0) * reach.x, middle.y + sine * reach.y);
                let mut events = vec![Event::PointerMoved(at)];
                if frame == 0
                {
                    events.push(button(at, true));
                }
                if frame.saturating_add(1) == of
                {
                    events.push(button(at, false));
                }
                events
            }
            Self::Zoom =>
            {
                let way = if part < 0.5 { 14.0 } else { -14.0 };
                vec![Event::PointerMoved(middle), Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, way), modifiers: Modifiers::NONE }]
            }
        };
    }
}

/// How long the parts of one frame took: what the program thinks, what it turns into
/// triangles, and what the graphics card gets and draws.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FrameTime
{
    pub(super) logic: Duration,
    pub(super) shapes: Duration,
    pub(super) drawing: Duration,
}

impl FrameTime
{
    fn whole(self) -> Duration
    {
        return self.logic.saturating_add(self.shapes).saturating_add(self.drawing);
    }
}

/// Time what `work` does.
pub(super) fn timed<Done>(work: impl FnOnce() -> Done) -> (Done, Duration)
{
    let begun = Instant::now();
    let done = work();
    return (done, begun.elapsed());
}

/// The time that so many of a hundred frames stay below.
fn below(times: &[FrameTime], of_hundred: usize, part: impl Fn(FrameTime) -> Duration) -> f64
{
    let mut all: Vec<Duration> = times.iter().map(|time| return part(*time)).collect();
    all.sort_unstable();
    let at = all.len().saturating_mul(of_hundred).div_ceil(100).saturating_sub(1);
    return all.get(at).map_or(0.0, |time| return time.as_secs_f64() * 1000.0);
}

/// One line for each motion: the usual frame with its parts, and the slow ones.
pub(super) fn in_words(measured: &[(Motion, Vec<FrameTime>)]) -> String
{
    let mut told = String::new();
    for (motion, times) in measured
    {
        let usual = |part: fn(FrameTime) -> Duration| return below(times, 50, part);
        let slowest = times.iter().copied().max_by_key(|time| return time.whole()).unwrap_or_default();
        let [logic, shapes, drawing] = [slowest.logic, slowest.shapes, slowest.drawing].map(|part| return part.as_secs_f64() * 1000.0);
        let _ = writeln!(
            told,
            "{}: {} frames, usually {:.1} ms (logic {:.1}, shapes {:.1}, drawing {:.1}), one in twenty {:.1} ms or more, the slowest {:.1} ms (logic {logic:.1}, shapes {shapes:.1}, drawing {drawing:.1})",
            motion.name(),
            times.len(),
            usual(FrameTime::whole),
            usual(|time| return time.logic),
            usual(|time| return time.shapes),
            usual(|time| return time.drawing),
            below(times, 95, FrameTime::whole),
            below(times, 100, FrameTime::whole),
        );
    }
    return told;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_drag_begins_and_ends_with_the_button_and_comes_back()
    {
        let events = |frame: u32| return Motion::Drag.events([1000.0, 800.0], frame, 60);
        let has = |frame: u32, wanted: bool| return events(frame).iter().any(|event| return matches!(event, Event::PointerButton { pressed, .. } if *pressed == wanted));
        assert!(has(0, true) && has(59, false) && !has(30, true) && !has(30, false));
        let at = |frame: u32| return events(frame).iter().find_map(|event| return if let Event::PointerMoved(at) = event { Some(*at) } else { None });
        let (first, half) = (at(0).expect("a place"), at(30).expect("a place"));
        assert!(first.distance(half) > 200.0, "far enough to bring new parts into sight");
        assert!(first.distance(at(59).expect("a place")) < 30.0);
    }

    #[test]
    fn the_usual_frame_and_the_slow_ones_are_told()
    {
        let time = |millis: u64| return FrameTime { logic: Duration::from_millis(millis), ..FrameTime::default() };
        let times: Vec<FrameTime> = (1..=100).map(time).collect();
        let told = in_words(&[(Motion::Zoom, times)]);
        assert!(told.starts_with("zoomed: 100 frames, usually 50.0 ms (logic 50.0, shapes 0.0"), "{told}");
        assert!(told.contains("one in twenty 95.0 ms or more, the slowest 100.0 ms"), "{told}");
        assert!(in_words(&[(Motion::Rest, Vec::new())]).starts_with("at rest: 0 frames"));
    }
}
