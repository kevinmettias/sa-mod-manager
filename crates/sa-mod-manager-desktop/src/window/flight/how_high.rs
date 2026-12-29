//! How high something lies among what stands around it: up on a roof, under a bridge, or
//! below the water.
//!
//! The files of a game say how high a thing lies above its sea. What that means for whoever
//! looks for it can only be told beside the world itself. Of that only the top of every few
//! metres is known, so nothing is said where the tops could deceive.

use eframe::egui::Pos2;

use super::Flown;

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
/// Around a place, each as far as one step ahead.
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
            _ => self.on_top(point),
        };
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
        slab([600.0, 200.0], [900.0, 212.0], [30.0; 2]);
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
    fn a_thing_is_on_the_roof_below_it_in_the_air_or_simply_there()
    {
        let roof = [500.0, 500.0];
        assert_eq!(how_high(roof, 31.0), "up 21");
        assert_eq!(how_high(roof, 60.0), "up 50");
        assert_eq!(how_high(roof, 18.0), "covered 8");
        assert_eq!(how_high(roof, 11.0), "covered");
        assert_eq!(how_high([750.0, 206.0], 31.0), "up 21", "on a bridge");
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
