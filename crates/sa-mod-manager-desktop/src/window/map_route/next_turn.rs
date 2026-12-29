//! The next turn on the way that leads on from the player, for somebody who drives and has no
//! time to look for their own place on a map.

/// All places here are in metres, the first number growing to the right of the map and the
/// second downwards.
type Place = [f64; 2];

/// The way is looked at in steps of so many metres, and no farther than this.
const STEP: f64 = 5.0;
const FARTHEST: f64 = 2000.0;
/// The direction before and after a place is that of so many metres: a road is drawn with
/// small kinks, and a corner is often cut.
const ARM: f64 = 18.0;
/// The way begins at the player and steps over to the middle of the road first: these metres
/// say nothing about where it leads.
const TO_ROAD: f64 = 9.0;
/// A way that bends less than this, in degrees, only goes on.
const TURNS: f64 = 38.0;
/// Whoever looks so far away from where the way begins has to turn around first.
const WRONG_WAY: f64 = 125.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NextTurn
{
    /// How many metres it is until there.
    pub(crate) away: f64,
    /// How much the way turns there, in degrees: to the right above nought, to the left below.
    pub(crate) angle: f64,
}

/// A way with the length up to each of its places.
struct Measured<'a>
{
    line: &'a [Place],
    lengths: Vec<f64>,
}

impl<'a> Measured<'a>
{
    fn of(line: &'a [Place]) -> Self
    {
        let mut length = 0.0;
        let mut lengths = Vec::with_capacity(line.len());
        let mut before = line.first().copied().unwrap_or_default();
        for place in line
        {
            length += (place[0] - before[0]).hypot(place[1] - before[1]);
            lengths.push(length);
            before = *place;
        }
        return Self { line, lengths };
    }

    fn whole(&self) -> f64
    {
        return self.lengths.last().copied().unwrap_or(0.0);
    }

    /// The place after so many metres.
    fn at(&self, length: f64) -> Option<Place>
    {
        let after = self.lengths.partition_point(|reached| return *reached < length);
        let to = self.line.get(after).or(self.line.last())?;
        let Some(before) = after.checked_sub(1) else
        {
            return Some(*to);
        };
        let (from, start) = (self.line.get(before)?, self.lengths.get(before)?);
        let long = self.lengths.get(after).map_or(0.0, |end| return end - start);
        let share = if long > 0.0 { ((length - start) / long).clamp(0.0, 1.0) } else { 0.0 };
        return Some([from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share]);
    }

    fn direction(&self, from: f64, to: f64) -> Option<Place>
    {
        let (from, to) = (self.at(from)?, self.at(to)?);
        let way = [to[0] - from[0], to[1] - from[1]];
        return (way[0].hypot(way[1]) > 0.5).then_some(way);
    }

    /// How much the way turns after so many metres. At its beginning it is told from where the
    /// player looks.
    fn turn_at(&self, length: f64, facing: Option<Place>) -> Option<f64>
    {
        let before = match facing
        {
            Some(facing) if length < ARM + TO_ROAD => facing,
            _ => self.direction((length - ARM).max(0.0), length)?,
        };
        let from = length.max(TO_ROAD);
        return Some(angle_between(before, self.direction(from, from + ARM)?));
    }
}

/// From one direction to another in degrees, growing to the right.
fn angle_between([x, y]: Place, [to_x, to_y]: Place) -> f64
{
    return (x * to_y - y * to_x).atan2(x * to_x + y * to_y).to_degrees();
}

/// The next turn on a way that begins at the player, who looks to `facing`. `None` when it
/// goes straight on for as far as it is worth telling.
pub(crate) fn next_turn(line: &[Place], facing: Option<Place>) -> Option<NextTurn>
{
    let way = Measured::of(line);
    if let Some(angle) = facing.zip(way.direction(TO_ROAD, TO_ROAD + ARM)).map(|(facing, ahead)| return angle_between(facing, ahead)).filter(|angle| return angle.abs() > WRONG_WAY)
    {
        return Some(NextTurn { away: 0.0, angle: 180.0_f64.copysign(angle) });
    }
    let mut sharpest: Option<NextTurn> = None;
    let mut length = STEP;
    while length < way.whole().min(FARTHEST)
    {
        let angle = way.turn_at(length, facing).unwrap_or(0.0);
        match sharpest
        {
            // The turn is where it is the sharpest.
            Some(turn) if angle.abs() < TURNS || angle.signum() != turn.angle.signum() => return Some(turn),
            Some(turn) if angle.abs() <= turn.angle.abs() => {}
            _ if angle.abs() >= TURNS => sharpest = Some(NextTurn { away: length, angle }),
            _ => {}
        }
        length += STEP;
    }
    return sharpest;
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests
{
    use super::*;

    const UP: Place = [0.0, -1.0];

    #[test]
    fn a_corner_is_told_with_its_side_and_how_far_it_is()
    {
        let right = next_turn(&[[0.0, 0.0], [0.0, -100.0], [80.0, -100.0]], Some(UP)).expect("a corner");
        assert!((right.away - 100.0).abs() <= STEP && (right.angle - 90.0).abs() < 15.0, "{right:?}");
        let left = next_turn(&[[0.0, 0.0], [0.0, -40.0], [-80.0, -40.0]], None).expect("a corner");
        assert!((left.away - 40.0).abs() <= STEP && left.angle < -75.0, "{left:?}");
    }

    #[test]
    fn a_kink_and_a_wide_bend_are_no_turn_and_the_first_of_two_corners_counts()
    {
        assert_eq!(next_turn(&[[0.0, 0.0], [0.0, -50.0], [3.0, -52.0], [3.0, -200.0]], Some(UP)), None);
        let wide: Vec<Place> = (0..=40_u8).map(|step| return (f64::from(step) * 2.25).to_radians()).map(|angle| return [300.0 - 300.0 * angle.cos(), -300.0 * angle.sin()]).collect();
        assert_eq!(next_turn(&wide, Some(UP)), None, "a motorway bends as well");
        let zigzag = next_turn(&[[0.0, 0.0], [0.0, -60.0], [60.0, -60.0], [60.0, -200.0]], Some(UP)).expect("two corners");
        assert!((zigzag.away - 60.0).abs() <= STEP && zigzag.angle > 0.0, "{zigzag:?}");
    }

    #[test]
    fn who_looks_the_wrong_way_turns_around_first()
    {
        let line = [[0.0, 0.0], [0.0, 90.0], [50.0, 90.0]];
        assert!(next_turn(&line, Some(UP)).is_some_and(|turn| return turn.away <= 0.0 && turn.angle.abs() > 179.0));
        assert!(next_turn(&line, Some([0.2, 1.0])).is_some_and(|turn| return turn.away > 80.0 && turn.angle < 0.0), "down is ahead there, so this is to the left");
    }

    #[test]
    fn the_step_to_the_middle_of_the_road_is_no_turn()
    {
        let beside = [[-6.0, 0.0], [0.0, -3.0], [0.0, -120.0], [70.0, -120.0]];
        let turn = next_turn(&beside, Some(UP)).expect("the corner farther on");
        assert!(turn.away > 110.0 && turn.angle > 75.0, "{turn:?}");
        assert_eq!(next_turn(&beside[..3], Some(UP)), None, "straight on");
        let at_corner = next_turn(&[[0.0, 0.0], [0.0, -4.0], [90.0, -4.0]], Some(UP)).expect("the corner is here");
        assert!(at_corner.away < 25.0 && at_corner.angle > 75.0, "{at_corner:?}");
    }

    #[test]
    fn nothing_is_told_of_a_way_without_a_length()
    {
        assert_eq!(next_turn(&[], Some(UP)), None);
        assert_eq!(next_turn(&[[5.0, 5.0]], Some(UP)), None);
        assert_eq!(next_turn(&[[5.0, 5.0], [5.0, 5.0]], None), None);
    }
}
