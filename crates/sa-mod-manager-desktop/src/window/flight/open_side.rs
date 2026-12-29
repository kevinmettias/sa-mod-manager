//! From which side a place is seen without a house before it.
//!
//! What stands right over the place is cut open. A tower halfway to the camera is not, and
//! its wall would fill the picture.

use std::f32::consts::TAU;

use super::{Flown, Pose, TILT_OF_VISIT};
use sa_mod_manager_world_flight::Camera;

/// So near to the place everything is cut open anyway, in metres.
const CUT_OPEN: f32 = 14.0;
/// The look is followed in steps of so many metres. A roof that is no higher above it than
/// the margin does not count: of the ground only the top of every few metres is known.
const STEP: f32 = 3.0;
const MARGIN: f32 = 1.0;
/// So many sides are tried, the nearest first, and where none is open it leans less.
const SIDES: u8 = 24;
const LEANS: [f32; 4] = [TILT_OF_VISIT, 0.75, 0.5, 0.25];

impl Flown
{
    /// Whether nothing stands before a place that is seen from so far away in this pose.
    pub(super) fn is_open_from(&self, place: [f32; 3], pose: Pose, away: f32) -> bool
    {
        let seen = Camera { target: place, distance: away, heading: pose.heading, tilt: pose.tilt, open_to: None }.seen(1.0);
        let mut near = CUT_OPEN;
        while near < away + STEP
        {
            let [x, y, height] = [0, 1, 2].map(|axis: usize| {
                let of = |place: [f32; 3]| return place.get(axis).copied().unwrap_or(0.0);
                return of(place) - of(seen.forward) * near;
            });
            if self.top_at([x, y]) > height + MARGIN
            {
                return false;
            }
            near += STEP;
        }
        return true;
    }

    /// The pose nearest to this one from which the place is in the open. In a narrow yard
    /// that is one from above.
    pub(super) fn open_pose(&self, place: [f32; 3], pose: Pose, away: f32) -> Pose
    {
        for tilt in LEANS
        {
            for side in 0..=SIDES / 2
            {
                let turn = f32::from(side) * TAU / f32::from(SIDES);
                let open = [turn, -turn].map(|turn| return Pose { heading: pose.heading + turn, tilt });
                if let Some(open) = open.into_iter().find(|pose| return self.is_open_from(place, *pose, away))
                {
                    return open;
                }
            }
        }
        return Pose { tilt: LEANS.last().copied().unwrap_or(pose.tilt), ..pose };
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::window::flight::Flight;

    /// A plain with a tower to the south of its middle, and walls all around it when asked.
    fn yard(is_closed: bool) -> Flight
    {
        let flight = Flight::over_a_plain(1000.0);
        let heights = flight.world().expect("it is there").heights();
        let tower = |[left, low]: [f32; 2], [right, high]: [f32; 2]| {
            let corner = |x: f32, y: f32| return [x, y, 200.0];
            heights.cover([corner(left, low), corner(right, low), corner(right, high)]);
            heights.cover([corner(left, low), corner(right, high), corner(left, high)]);
        };
        tower([470.0, 440.0], [530.0, 470.0]);
        if is_closed
        {
            tower([470.0, 530.0], [530.0, 560.0]);
            tower([440.0, 440.0], [470.0, 560.0]);
            tower([530.0, 440.0], [560.0, 560.0]);
        }
        return flight;
    }

    const MIDDLE: [f32; 3] = [500.0, 500.0, 10.0];

    #[test]
    fn a_tower_before_the_place_is_gone_around()
    {
        let flight = yard(false);
        let flown = flight.world().expect("it is there");
        let north = Pose { heading: 0.0, tilt: TILT_OF_VISIT };
        assert!(!flown.is_open_from(MIDDLE, north, 116.0), "the camera would stand behind the tower");
        let open = flown.open_pose(MIDDLE, north, 116.0);
        assert!(flown.is_open_from(MIDDLE, open, 116.0));
        assert!(open.heading.abs() > 0.3 && open.heading.abs() < 1.6 && (open.tilt - TILT_OF_VISIT).abs() < 1e-3, "it goes no further than it has to: {open:?}");
        let south = Pose { heading: 3.1, ..north };
        assert_eq!(flown.open_pose(MIDDLE, south, 116.0), south, "it stays where nothing is in the way");
    }

    #[test]
    fn a_yard_is_seen_from_above()
    {
        let flight = yard(true);
        let flown = flight.world().expect("it is there");
        let open = flown.open_pose(MIDDLE, Pose { heading: 0.0, tilt: TILT_OF_VISIT }, 116.0);
        assert!(open.tilt < 0.4, "{open:?}");
    }
}
