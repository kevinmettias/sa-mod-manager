//! What is left of a way for somebody who goes along it.

use super::super::route::distance;
use super::Leg;

/// So far ahead on the way the player can have come since the last look. Without an end
/// a way that comes back to where it was would be cut short there.
const LOOK_AHEAD: f64 = 150.0;

/// The place of the line from `from` to `to` that is nearest to another one, and how far
/// along it lies, from 0 to 1.
fn nearest_between([from_x, from_y]: [f64; 2], [to_x, to_y]: [f64; 2], [x, y]: [f64; 2]) -> ([f64; 2], f64)
{
    let (across, along) = (to_x - from_x, to_y - from_y);
    let square = across * across + along * along;
    let part = if square > 0.0 { (((x - from_x) * across + (y - from_y) * along) / square).clamp(0.0, 1.0) } else { 0.0 };
    return ([from_x + across * part, from_y + along * part], part);
}

impl Leg
{
    /// The way that is left from the place of the line nearest to `place`. Nothing when
    /// that is farther than `reach` away: whoever is there has left the way.
    #[must_use]
    pub fn left_from(&self, place: [f64; 2], reach: f64) -> Option<Self>
    {
        let mut walked = 0.0;
        let mut nearest: Option<(f64, usize, [f64; 2], f64)> = None;
        for (index, (from, to)) in self.line.iter().zip(self.line.iter().skip(1)).enumerate()
        {
            if walked > LOOK_AHEAD
            {
                break;
            }
            let (on_line, part) = nearest_between(*from, *to, place);
            let beside = distance(on_line, place);
            let length = distance(*from, *to);
            if nearest.is_none_or(|(least, ..)| return beside < least)
            {
                nearest = Some((beside, index, on_line, walked + length * part));
            }
            walked += length;
        }
        let (_, index, on_line, gone) = nearest.filter(|(beside, ..)| return *beside <= reach)?;
        let whole: f64 = self.line.iter().zip(self.line.iter().skip(1)).map(|(from, to)| return distance(*from, *to)).sum();
        let share = if whole > 0.0 { ((whole - gone) / whole).clamp(0.0, 1.0) } else { 0.0 };
        let mut line = vec![on_line];
        line.extend(self.line.iter().skip(index.saturating_add(1)));
        return Some(Self {
            on_road: self.road_left(index),
            line,
            length: self.length * share,
            seconds: self.seconds.map(|seconds| return seconds * share),
        });
    }

    /// Which places of the line are on roads once it begins between the one at `index`
    /// and the next.
    fn road_left(&self, index: usize) -> [usize; 2]
    {
        let [from, to] = self.on_road;
        if from >= to
        {
            return self.on_road;
        }
        let shifted = |place: usize| return place.saturating_sub(index);
        // With the roads behind, the place where it begins stands for them: the rest is
        // beside the roads, and not a way that needs none.
        return [shifted(from), shifted(to).max(1)];
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Beside the road, along it with one corner, and beside it again.
    fn way() -> Leg
    {
        return Leg {
            line: vec![[0.0, 0.0], [10.0, 0.0], [60.0, 0.0], [60.0, 50.0], [60.0, 60.0]],
            on_road: [1, 4],
            length: 120.0,
            seconds: Some(12.0),
        };
    }

    #[test]
    fn a_way_gets_shorter_as_it_is_travelled()
    {
        let left = way().left_from([35.0, 4.0], 10.0).expect("it is on the way");
        assert_eq!(left.line, [[35.0, 0.0], [60.0, 0.0], [60.0, 50.0], [60.0, 60.0]]);
        assert_eq!((left.length, left.seconds), (85.0, Some(8.5)));
        assert_eq!(left.on_road, [0, 3], "it begins on the road");
        let again = left.left_from([61.0, 20.0], 10.0).expect("it is on what was left");
        assert_eq!((again.line.first(), again.length, again.on_road), (Some(&[60.0, 20.0]), 40.0, [0, 2]));
    }

    #[test]
    fn the_last_bit_beside_the_road_stays_beside_it()
    {
        let left = way().left_from([60.0, 55.0], 10.0).expect("it is on the way");
        assert_eq!((left.line.len(), left.on_road, left.length), (2, [0, 1], 5.0));
        let begins = way().left_from([5.0, 0.0], 10.0).expect("it is on the way");
        assert_eq!((begins.line.len(), begins.on_road), (5, [1, 4]), "the road is still ahead");
    }

    #[test]
    fn who_is_too_far_from_the_way_has_left_it()
    {
        assert_eq!(way().left_from([35.0, 30.0], 10.0), None);
        assert_eq!(Leg::default().left_from([0.0, 0.0], 10.0), None);
        // The way comes back to where it began, much later.
        let back = Leg { line: vec![[0.0, 0.0], [400.0, 0.0], [400.0, 5.0], [0.0, 5.0]], ..Leg::default() };
        let left = back.left_from([2.0, 4.0], 10.0).expect("it is at its begin");
        assert_eq!(left.line.len(), 4, "and not at its end");
    }

    #[test]
    fn a_way_through_the_air_stays_one()
    {
        let left = Leg::straight([0.0, 0.0], [100.0, 0.0], Some(10.0)).left_from([25.0, 1.0], 5.0).expect("it is on the way");
        assert_eq!((left.on_road, left.length, left.seconds), ([0, 0], 75.0, Some(7.5)));
    }
}
