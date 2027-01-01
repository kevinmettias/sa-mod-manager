//! How high something lies among what stands around it: up on a roof, under a bridge, or
//! below the water.
//!
//! The files of a game say how high a thing lies above its sea. What that means for whoever
//! looks for it can only be told beside the world itself. Of that only the top of every few
//! metres is known, so nothing is said where the tops could deceive.

use eframe::egui::Pos2;

use super::{Camera, Flown};

/// So much higher than the ground around it something is no longer on the ground, in metres.
const UP: f32 = 5.0;
/// So far below the water it is in it: a boat is not. Lower than the sea nothing is seen
/// from above.
const DIPPED: f32 = 1.5;
/// So near to what lies in the sea there is open water in as many of the eight directions,
/// also below a wide bridge. A tunnel at the shore has less.
const WATER_IN_REACH: f32 = 64.0;
const OPEN_SIDES: usize = 3;
/// So much room is below a bridge or a roof that somebody can stand there.
const HEADROOM: f32 = 3.0;
/// So far to each side the roof has to go on. A wall has a street on one of its sides.
const UNDER_ROOF: f32 = 8.0;
/// Nobody walks up more than this from one step to the next; it is the edge of a roof.
const EDGE: f32 = 3.0;
const STEP: f32 = 4.0;
/// A roof has an edge nearer than this, to every side.
const WIDE: f32 = 40.0;
/// A bridge and a long roof go on to two sides, and a hill to more.
const SIDES_OF_A_HILL: usize = 3;
/// So far beside the edge of a house is the street. The door of a shop lies where the top is
/// that of its roof.
const BESIDE_A_WALL: f32 = 6.0;
/// Around a place, each as far as one step ahead. The one across is four further on.
const AROUND: [[f32; 2]; 8] = [[1.0, 0.0], [0.7, 0.7], [0.0, 1.0], [-0.7, 0.7], [-1.0, 0.0], [-0.7, -0.7], [0.0, -1.0], [0.7, -0.7]];

/// How something lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HowHigh
{
    /// So many metres below the water.
    UnderWater(f32),
    /// In a tunnel, or in water with something wide over it; that cannot be told apart.
    Below,
    /// Up on something or in the air, so many metres above the ground around it.
    Up(f32),
    /// With something over it, and how far up it is when it is not on the ground.
    Covered(Option<f32>),
}

impl Flown
{
    /// When looking downhill, the eye itself can end up in the hillside.
    /// Keep the focus and zoom, and let the camera lean again as the ground
    /// falls away. A narrow wall or a single roof still uses the cutaway.
    pub(super) fn above_hills(&self, mut camera: Camera, [x, y]: [f32; 2]) -> Camera
    {
        let seen = camera.seen(1.0);
        let [east, north, _] = seen.right;
        let [eye_x, eye_y, _] = seen.eye;
        let clearance = (camera.distance * 0.08).clamp(3.0, 12.0);
        let ground = |part: f32| {
            let across = |offset: f32| return self.top_at([
                x + (eye_x - x) * part + east * offset,
                y + (eye_y - y) * part + north * offset,
            ]);
            return across(0.0).min(across(UNDER_ROOF)).min(across(-UNDER_ROOF));
        };
        let high = ground(1.0);
        let middle = ground(0.5);
        let focus = camera.target[2];
        if middle <= focus + EDGE || high <= middle + EDGE
        {
            // On a cross slope a wide cutaway can still dig out a bank
            // beside the player. If the sight line is clear, only leave
            // room around the marker for foliage (absent from Heights).
            if let Some((place, radius)) = &mut camera.open_to
                && *radius > super::OPEN_AROUND_PLACE
            {
                let [a, b, c] = *place;
                let way = [a - eye_x, b - eye_y, c - seen.eye[2]];
                if self.heights.met(seen.eye, way, 0.94).is_none()
                {
                    *radius = STEP;
                }
            }
            return camera;
        }
        // The building cutaway would carve a black pit in a continuous
        // slope. Look over both halves of the slope instead. Keep the
        // requested angle in the controls for when the ground levels out.
        let rise = (high - focus).max(2.0 * (middle - focus)) + clearance;
        camera.tilt = camera.tilt.min((rise / camera.distance).min(0.90).acos());
        camera.open_to = None;
        return camera;
    }

    /// Where a mark stands for something at a point of the map, that lies so high. What is
    /// in the sea or underground has its mark where that begins. `is_open` says that what
    /// stands over it is cut away.
    pub(crate) fn foot(&self, point: Pos2, height: Option<f32>, is_open: bool) -> [f32; 3]
    {
        let [x, y] = self.in_world(point);
        return match height
        {
            Some(height) if height > self.sea - DIPPED => [x, y, height],
            _ if is_open => self.on_street(point),
            _ => self.on_ground(point),
        };
    }

    /// Where somebody stands at a point of the map: on the street before a house and not on its
    /// roof, but on a bridge and not below it.
    pub(crate) fn on_ground(&self, point: Pos2) -> [f32; 3]
    {
        let [x, y] = self.in_world(point);
        let (top, around) = self.tops_around([x, y]);
        let is_low = |way: usize| return way.checked_rem(AROUND.len()).and_then(|way| return around.get(way)).is_some_and(|height| return *height < top - EDGE);
        // It goes on to two sides across from each other, and down between them on both.
        let is_bridge = (0..4_usize).any(|way| {
            let is_down_from = |first: usize| return (1..4_usize).any(|more| return is_low(first.saturating_add(more)));
            let across = way.saturating_add(4);
            return !is_low(way) && !is_low(across) && is_down_from(way) && is_down_from(across);
        });
        let lowest = around.into_iter().fold(top, f32::min);
        return [x, y, if is_bridge || lowest >= top - EDGE { top } else { lowest }];
    }

    /// The top of a place, and those of eight others a few metres away from it.
    fn tops_around(&self, [x, y]: [f32; 2]) -> (f32, [f32; 8])
    {
        return (self.top_at([x, y]), AROUND.map(|[aside, ahead]| return self.top_at([x + aside * BESIDE_A_WALL, y + ahead * BESIDE_A_WALL])));
    }

    /// Where somebody is who was so high a moment ago: still on the bridge, or still on the
    /// street that runs along the houses.
    pub(crate) fn under_way(&self, point: Pos2, before: f32) -> [f32; 3]
    {
        let place = self.in_world(point);
        let (top, around) = self.tops_around(place);
        let lowest = around.into_iter().fold(top, f32::min);
        let away = |height: f32| return (height - before).abs();
        return [place[0], place[1], if away(lowest) < away(top) { lowest } else { top }];
    }

    /// How something lies there; `None` when it simply is on the ground.
    pub(crate) fn how_high(&self, point: Pos2, height: f32) -> Option<HowHigh>
    {
        let place = self.in_world(point);
        let top = self.top_at(place);
        let beside = |[aside, ahead]: [f32; 2], far: f32| return self.top_at([place[0] + aside * far, place[1] + ahead * far]);
        // Outside of what the game covers with water the sea goes on, and it can go on below the
        // land, where it is not open.
        let is_low = height < self.sea - DIPPED;
        let is_open = |level: &f32| return self.street(place) <= *level || AROUND.into_iter().filter(|way| return beside(*way, WATER_IN_REACH) <= *level).count() >= OPEN_SIDES;
        let level = self.scene.water_over([place[0], place[1], height + DIPPED]).or(is_low.then_some(self.sea)).filter(is_open);
        if level.is_some() || is_low
        {
            return Some(level.map_or(HowHigh::Below, |level| return HowHigh::UnderWater(level - height)));
        }
        let up = Some(height - self.street(place)).filter(|up| return *up >= UP);
        let is_over = |top: f32| return top > height + HEADROOM;
        if is_over(top) && AROUND.into_iter().all(|way| return is_over(beside(way, UNDER_ROOF)))
        {
            return Some(HowHigh::Covered(up));
        }
        let is_on_top = height < top + EDGE;
        return up.filter(|_| return !(is_on_top && self.is_walked_up_to(place))).map(HowHigh::Up);
    }

    /// Whether the ground goes on from there without an edge in several directions, as it does
    /// on a hill and not on a roof.
    fn is_walked_up_to(&self, [x, y]: [f32; 2]) -> bool
    {
        let goes_on = |[aside, ahead]: &[f32; 2]| {
            let mut far = 0.0;
            let mut before = self.top_at([x, y]);
            while far < WIDE
            {
                far += STEP;
                let next = self.top_at([x + aside * far, y + ahead * far]);
                if (next - before).abs() > EDGE
                {
                    return false;
                }
                before = next;
            }
            return true;
        };
        return AROUND.iter().filter(|way| return goes_on(way)).count() >= SIDES_OF_A_HILL;
    }
}

#[cfg(test)]
mod tests
{
    use super::HowHigh;
    use crate::window::flight::Flight;
    use eframe::egui::pos2;

    /// A plain at 10 m with a roof at 30 m over its middle, a wall and a slope.
    fn town() -> Flight
    {
        let flight = Flight::over_a_plain(1000.0);
        let heights = flight.world().expect("it is there").heights();
        let slab = |[left, low]: [f32; 2], [right, high]: [f32; 2], rise: [f32; 2]| {
            let corner = |x: f32, y: f32, up: f32| return [x, y, up];
            heights.cover([corner(left, low, rise[0]), corner(right, low, rise[1]), corner(right, high, rise[1])]);
            heights.cover([corner(left, low, rise[0]), corner(right, high, rise[1]), corner(left, high, rise[0])]);
        };
        slab([484.0, 484.0], [516.0, 516.0], [30.0; 2]);
        slab([700.0, 480.0], [702.0, 520.0], [30.0; 2]);
        slab([100.0, 700.0], [200.0, 800.0], [10.0, 50.0]);
        slab([600.0, 200.0], [900.0, 207.0], [30.0; 2]);
        return flight;
    }

    fn how_high([x, y]: [f32; 2], height: f32) -> String
    {
        let flight = town();
        let found = flight.world().expect("it is there").how_high(pos2(x / 1000.0, 1.0 - y / 1000.0), height);
        let words = |name: &str, up: f32| return format!("{name} {up:.0}");
        return match found
        {
            None => "there".to_string(),
            Some(HowHigh::UnderWater(deep)) => words("water", deep),
            Some(HowHigh::Below) => "below".to_string(),
            Some(HowHigh::Up(up)) => words("up", up),
            Some(HowHigh::Covered(up)) => up.map_or_else(|| return "covered".to_string(), |up| return words("covered", up)),
        };
    }

    #[test]
    fn looking_down_a_hill_keeps_the_eye_above_it_without_changing_the_zoom()
    {
        let flight = town();
        let flown = flight.world().expect("it is there");
        let angle = |x, y| return super::Camera {
            heading: -std::f32::consts::FRAC_PI_2, tilt: 1.40,
            open_to: Some(([x, y, 11.0], 24.0)),
            ..super::Camera::above([x, y, 10.0], 60.0)
        };
        let low = angle(100.0, 750.0);
        let clear = flown.above_hills(low, [100.0, 750.0]);
        let [x, y, z] = clear.seen(1.0).eye;
        assert!(z > flown.top_at([x, y]) + 2.0);
        assert!(clear.open_to.is_none(), "the cutaway would punch a hole in the hill");
        assert_eq!((clear.target, clear.distance), (low.target, low.distance));
        let roof = angle(445.0, 500.0);
        assert_eq!(flown.above_hills(roof, [445.0, 500.0]), roof);
        let open = flown.above_hills(angle(420.0, 350.0), [420.0, 350.0]);
        assert_eq!(open.open_to.map(|(_, radius)| return radius), Some(super::STEP));
    }

    #[test]
    fn a_thing_is_on_the_roof_below_it_in_the_air_or_simply_there()
    {
        let roof = [500.0, 500.0];
        assert_eq!(how_high(roof, 31.0), "up 21");
        assert_eq!(how_high(roof, 60.0), "up 50");
        assert_eq!(how_high(roof, 18.0), "covered 8");
        assert_eq!(how_high(roof, 11.0), "covered");
        assert_eq!(how_high([750.0, 204.0], 31.0), "up 21", "on a bridge");
        assert_eq!(how_high([300.0, 300.0], 11.0), "there");
        assert_eq!(how_high([300.0, 300.0], 40.0), "up 30");
        assert_eq!(how_high([300.0, 300.0], -4.0), "below");
    }

    #[test]
    fn a_wall_is_no_roof_and_a_hill_is_ground()
    {
        assert_eq!(how_high([701.0, 500.0], 12.0), "there", "something is painted on the wall");
        assert_eq!(how_high([701.0, 500.0], 20.0), "up 10");
        assert_eq!(how_high([170.0, 750.0], 39.0), "there", "halfway up the slope");
    }

    #[test]
    fn who_is_at_a_door_stands_on_the_street_and_who_is_on_a_bridge_on_that()
    {
        let flight = town();
        let flown = flight.world().expect("it is there");
        let height = |x: f32, y: f32| return format!("{:.0}", flown.on_ground(pos2(x / 1000.0, 1.0 - y / 1000.0))[2]);
        assert_eq!(height(500.0, 500.0), "30", "in the middle of a roof");
        assert_eq!(height(485.0, 500.0), "10", "at the wall of the house");
        assert_eq!(height(485.0, 485.0), "10", "at its corner");
        assert_eq!(height(750.0, 204.0), "30", "on the bridge");
        assert_eq!(height(300.0, 300.0), "10");
    }

    #[test]
    fn who_drives_stays_on_the_bridge_and_on_the_street_beside_a_house()
    {
        let flight = town();
        let flown = flight.world().expect("it is there");
        let height = |x: f32, y: f32, before: f32| return format!("{:.0}", flown.under_way(pos2(x / 1000.0, 1.0 - y / 1000.0), before)[2]);
        assert_eq!([height(750.0, 201.0, 29.0), height(750.0, 201.0, 11.0)], ["30", "10"], "at the edge of the bridge, and coming out below it");
        assert_eq!([height(485.0, 500.0, 10.0), height(300.0, 300.0, 30.0)], ["10", "10"]);
    }

    #[test]
    fn what_lies_in_the_sea_is_so_deep_in_it()
    {
        assert_eq!(how_high([1040.0, 500.0], -8.0), "water 8");
        assert_eq!(how_high([1040.0, 500.0], 0.3), "there");
        assert_eq!(how_high([980.0, 500.0], -8.0), "water 8", "below a pier");
    }

    #[test]
    fn a_mark_stands_as_high_as_its_thing_and_never_in_the_sea()
    {
        let flight = town();
        let flown = flight.world().expect("it is there");
        let roof = pos2(0.5, 0.5);
        let is_at = |[_, _, height]: [f32; 3], wanted: f32| assert!((height - wanted).abs() < 0.5, "{height} and not {wanted}");
        is_at(flown.foot(roof, Some(16.0), false), 16.0);
        is_at(flown.foot(roof, None, false), 30.0);
        is_at(flown.foot(roof, None, true), 10.0);
        is_at(flown.foot(roof, Some(-60.0), false), 30.0);
        is_at(flown.foot(roof, Some(-60.0), true), 10.0);
        is_at(flown.foot(pos2(1.04, 0.5), Some(-8.0), false), 0.0);
    }
}
