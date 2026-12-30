//! The shadows that are there already. The sun stands still, so one stays right for as long
//! as it reaches around what is looked at. Drawing both takes far longer than drawing the
//! picture, and while somebody moves the view that would have to happen for every picture.

use std::time::{Duration, Instant};

use super::sunlight::SunView;
use crate::camera::Camera;

/// So much further than it has to the close shadow reaches, and the wide one. Two different
/// numbers, or both would have to be drawn anew for the same picture.
const ROOM: [f32; 2] = [1.3, 1.5];
/// While new things come one after the other, a shadow is drawn anew this often.
const REST: Duration = Duration::from_millis(250);

struct Kept
{
    view: SunView,
    since: Instant,
    /// Something stands in the world now that throws none in it.
    is_outdated: bool,
}

/// A shadow for a picture, and whether it has to be drawn before.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wanted
{
    pub(super) view: SunView,
    pub(super) is_new: bool,
}

pub(super) struct KeptShadows
{
    kept: [Option<Kept>; 2],
    room: [f32; 2],
}

impl KeptShadows
{
    /// For a view that moves.
    pub(super) fn for_moving() -> Self
    {
        return Self { kept: [None, None], room: ROOM };
    }

    /// For a single picture: as fine as they can be.
    pub(super) fn for_one_picture() -> Self
    {
        return Self { kept: [None, None], room: [1.0; 2] };
    }

    /// Something came into the world, or went.
    pub(super) fn outdate(&mut self)
    {
        for kept in self.kept.iter_mut().flatten()
        {
            kept.is_outdated = true;
        }
    }

    pub(super) fn is_outdated(&self) -> bool
    {
        return self.kept.iter().flatten().any(|kept| return kept.is_outdated);
    }

    /// The shadows for what this camera sees. `is_calm` says that nothing new came lately, so
    /// that it is worth it to draw what is outdated.
    pub(super) fn of(&mut self, camera: &Camera, toward_sun: [f32; 3], is_calm: bool) -> [Wanted; 2]
    {
        let [close, wide] = SunView::both(camera, toward_sun);
        let [kept_close, kept_wide] = &mut self.kept;
        let close = wanted(kept_close, close, (self.room[0], is_calm));
        // One of them for each picture, unless there is no other way.
        return [close, wanted(kept_wide, wide, (self.room[1], is_calm && !close.is_new))];
    }
}

fn wanted(kept: &mut Option<Kept>, least: SunView, (room, is_calm): (f32, bool)) -> Wanted
{
    let good = kept.as_ref().filter(|kept| {
        let is_due = kept.is_outdated && (is_calm || kept.since.elapsed() > REST);
        return !is_due && kept.view.is_enough_for(&least);
    });
    if let Some(good) = good
    {
        return Wanted { view: good.view, is_new: false };
    }
    let view = least.with_room(room);
    *kept = Some(Kept { view, since: Instant::now(), is_outdated: false });
    return Wanted { view, is_new: true };
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn camera(x: f32, distance: f32) -> Camera
    {
        return Camera { target: [x, 0.0, 0.0], distance, heading: 0.0, tilt: 0.6, open_to: None };
    }

    fn sun() -> [f32; 3]
    {
        return sa_mod_manager_world_scene::Sky::day().toward_sun;
    }

    fn new(shadows: &mut KeptShadows, x: f32, distance: f32) -> [bool; 2]
    {
        return shadows.of(&camera(x, distance), sun(), true).map(|wanted| return wanted.is_new);
    }

    #[test]
    fn a_shadow_stays_while_the_view_moves_a_little()
    {
        let mut shadows = KeptShadows::for_moving();
        assert_eq!(new(&mut shadows, 0.0, 500.0), [true, true]);
        assert_eq!(new(&mut shadows, 60.0, 500.0), [false, false]);
        assert_eq!(new(&mut shadows, 0.0, 560.0), [false, false], "a little farther away");
        assert_eq!(new(&mut shadows, 260.0, 500.0), [true, false], "the wide one reaches further");
        assert_eq!(new(&mut shadows, 260.0, 120.0), [true, true], "from close by the kept ones are too coarse");
    }

    #[test]
    fn another_time_of_day_draws_its_shadows_anew()
    {
        let mut shadows = KeptShadows::for_moving();
        assert_eq!(new(&mut shadows, 0.0, 500.0), [true, true]);
        let evening = sa_mod_manager_world_scene::Sky::at_hour(17.0).toward_sun;
        let again = shadows.of(&camera(0.0, 500.0), evening, true).map(|wanted| return wanted.is_new);
        assert_eq!(again, [true, true], "shadows of another sun are drawn anew");
        let kept = shadows.of(&camera(0.0, 500.0), evening, true).map(|wanted| return wanted.is_new);
        assert_eq!(kept, [false, false], "and then both stand for that sun");
    }

    #[test]
    fn what_is_new_throws_a_shadow_soon_and_not_both_in_one_picture()
    {
        let mut shadows = KeptShadows::for_moving();
        new(&mut shadows, 0.0, 500.0);
        shadows.outdate();
        let hasty = shadows.of(&camera(0.0, 500.0), sun(), false).map(|wanted| return wanted.is_new);
        assert_eq!(hasty, [false, false], "more comes every moment");
        assert!(shadows.is_outdated());
        assert_eq!(new(&mut shadows, 0.0, 500.0), [true, false]);
        assert_eq!(new(&mut shadows, 0.0, 500.0), [false, true]);
        assert!(!shadows.is_outdated());
    }

    #[test]
    fn the_parts_of_one_picture_share_the_finest_shadows()
    {
        let mut shadows = KeptShadows::for_one_picture();
        let [first, _] = shadows.of(&camera(0.0, 500.0), sun(), true);
        let [again, _] = shadows.of(&camera(0.0, 500.0), sun(), true);
        assert!(first.is_new && !again.is_new);
        let [least, _] = SunView::both(&camera(0.0, 500.0), sun());
        assert!((first.view.point() - least.point()).abs() < 1e-6);
    }
}
