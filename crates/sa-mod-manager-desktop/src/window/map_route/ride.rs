//! A route that is shown before anybody drives it: somebody who is not there goes along it from
//! stop to stop, faster than any car, and slows down where there is something to do.

use std::sync::Arc;
use super::measured::{Measured, Place};
use super::{Leg, MapRoute};

/// A way from one stop to the next takes about so many seconds, however long it is, but nobody
/// goes slower or faster than this, in metres a second.
const SECONDS_TO_A_STOP: f64 = 12.0;
const SLOWEST: f64 = 30.0;
const FASTEST: f64 = 230.0;
/// So many times as fast for those who only want to see where it leads.
const HURRIED: f64 = 2.5;
/// How soon it is as fast as that: the larger, the sooner.
const PICKS_UP: f64 = 1.1;
/// Before a stop it goes this fast at least, and by so much faster for each metre that is left.
const ARRIVES: f64 = 9.0;
const SLOWS_DOWN: f64 = 1.1;
/// It stays at a stop for so many seconds.
const STAYS: f64 = 1.8;
/// It looks to where it will be in so many seconds, between these many metres ahead.
const LOOKS_AHEAD: f64 = 0.45;
const AHEAD: [f64; 2] = [12.0, 60.0];
/// A picture that took longer than this does not make it jump.
const LONGEST_STEP: f64 = 0.1;

/// One way of it, with the number that the stop at its end has on the route.
struct Way
{
    way: Measured<Vec<Place>>,
    stop: usize,
}

pub(crate) struct Ride
{
    ways: Vec<Way>,
    /// Which of them it is on, and how many metres of that lie behind it.
    at: usize,
    gone: f64,
    speed: f64,
    /// So many seconds it still stays at a stop.
    stays: Option<f64>,
    pub(crate) is_held: bool,
    pub(crate) is_hurried: bool,
}

impl Ride
{
    /// Along all that is ahead of a route. `None` when that is nothing.
    pub(crate) fn along(route: &MapRoute) -> Option<Self>
    {
        let way = |(leg, (stop, _)): (&Arc<Leg>, _)| return Way { way: Measured::of(leg.line.clone()), stop };
        let ways: Vec<Way> = route.ahead().iter().zip(route.way_ahead()).map(way).filter(|way| return way.way.whole() > 0.0).collect();
        return (!ways.is_empty()).then(|| return Self { ways, at: 0, gone: 0.0, speed: 0.0, stays: None, is_held: false, is_hurried: false });
    }

    /// Go on for so many seconds. Returns the number of the stop that comes next, when it goes
    /// on from one.
    pub(crate) fn go(&mut self, seconds: f64) -> Option<usize>
    {
        let whole = self.ways.get(self.at)?.way.whole();
        if self.is_held
        {
            return None;
        }
        let seconds = seconds.clamp(0.0, LONGEST_STEP);
        if let Some(stays) = &mut self.stays
        {
            *stays -= seconds;
            if *stays > 0.0
            {
                return None;
            }
            (self.stays, self.gone, self.speed) = (None, 0.0, 0.0);
            self.at = self.at.saturating_add(1);
            return self.ways.get(self.at).map(|way| return way.stop);
        }
        let hurried = if self.is_hurried { HURRIED } else { 1.0 };
        let usual = (whole / SECONDS_TO_A_STOP).clamp(SLOWEST, FASTEST) * hurried;
        self.speed += (usual - self.speed) * (PICKS_UP * hurried * seconds).min(1.0);
        self.speed = self.speed.min(ARRIVES + (whole - self.gone) * SLOWS_DOWN * hurried);
        self.gone += self.speed * seconds;
        if self.gone >= whole
        {
            (self.gone, self.stays) = (whole, Some(STAYS / hurried));
        }
        return None;
    }

    pub(crate) fn is_over(&self) -> bool
    {
        return self.at >= self.ways.len();
    }

    /// Where it is, and the way it looks. After the last stop it is still there.
    pub(crate) fn place(&self) -> Option<(Place, Option<Place>)>
    {
        let Way { way, .. } = self.ways.get(self.at).or(self.ways.last())?;
        let gone = if self.is_over() { way.whole() } else { self.gone };
        let [least, most] = AHEAD;
        let ahead = (self.speed * LOOKS_AHEAD).clamp(least, most);
        // At the end of the way it looks where it came to.
        let from = gone.min(way.whole() - ahead).max(0.0);
        let forward = way.direction(from, from + ahead).map(|[x, y]| {
            let long = x.hypot(y);
            return [x / long, y / long];
        });
        return Some((way.at(gone)?, forward));
    }

    /// How much of the whole way lies behind it, 0 to 1.
    pub(crate) fn share(&self) -> f32
    {
        let whole: f64 = self.ways.iter().map(|way| return way.way.whole()).sum();
        let behind: f64 = self.ways.iter().take(self.at).map(|way| return way.way.whole()).sum();
        let gone = if self.is_over() { 0.0 } else { self.gone };
        // cast: allow this is a share
        return if whole > 0.0 { ((behind + gone) / whole) as f32 } else { 0.0 };
    }

    /// Where it began.
    pub(crate) fn start(&self) -> Option<[f64; 2]>
    {
        return self.ways.first()?.way.at(0.0);
    }

    /// Be where so many stops and such a part of the way to the next one lie behind it, and
    /// stay there. Returns the number of that stop.
    pub(crate) fn hold_at(&mut self, stops: f64) -> Option<usize>
    {
        let stops = stops.max(0.0);
        // cast: allow a route has some hundred stops
        self.at = (stops as usize).min(self.ways.len().saturating_sub(1));
        let way = self.ways.get(self.at)?;
        (self.gone, self.speed, self.is_held) = (way.way.whole() * stops.fract(), SLOWEST, true);
        return Some(way.stop);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn ride(lines: &[&[Place]]) -> Ride
    {
        let ways = lines.iter().zip(3..).map(|(line, stop)| return Way { way: Measured::of(line.to_vec()), stop }).collect();
        return Ride { ways, at: 0, gone: 0.0, speed: 0.0, stays: None, is_held: false, is_hurried: false };
    }

    /// Go until something is told, and say after how many seconds that was.
    fn until_told(ride: &mut Ride) -> (f64, Option<usize>)
    {
        let mut seconds = 0.0;
        while seconds < 200.0 && !ride.is_over()
        {
            seconds += 0.02;
            if let Some(stop) = ride.go(0.02)
            {
                return (seconds, Some(stop));
            }
        }
        return (seconds, None);
    }

    #[test]
    fn it_goes_from_stop_to_stop_and_stays_a_moment_at_each()
    {
        let mut ride = ride(&[&[[0.0, 0.0], [900.0, 0.0]], &[[900.0, 0.0], [900.0, 60.0]]]);
        ride.go(0.02);
        assert!(ride.place().is_some_and(|([x, _], forward)| return x < 1.0 && forward == Some([1.0, 0.0])), "it begins slowly");
        let (seconds, stop) = until_told(&mut ride);
        assert_eq!(stop, Some(4), "the number of the second stop");
        assert!(seconds > 12.0 && seconds < 25.0, "{seconds}");
        let (seconds, stop) = until_told(&mut ride);
        assert_eq!(stop, None);
        assert!(ride.is_over() && seconds < 10.0, "a short way takes less: {seconds}");
        assert!((ride.share() - 1.0).abs() < 1e-6);
        assert_eq!(ride.place(), Some(([900.0, 60.0], Some([0.0, 1.0]))), "it stands at the last one");
    }

    #[test]
    fn a_long_way_is_gone_faster_and_a_hurried_one_faster_still()
    {
        let far: &[Place] = &[[0.0, 0.0], [5000.0, 0.0]];
        let mut usual = ride(&[far]);
        let mut hurried = Ride { is_hurried: true, ..ride(&[far]) };
        let ((usual, _), (hurried, _)) = (until_told(&mut usual), until_told(&mut hurried));
        assert!(usual < 40.0 && hurried < usual * 0.6, "{usual} and {hurried}");
    }

    #[test]
    fn it_stands_still_while_it_is_held_and_never_jumps()
    {
        let mut ride = ride(&[&[[0.0, 0.0], [1000.0, 0.0]]]);
        ride.hold_at(0.5);
        ride.go(1.0);
        assert!(ride.place().is_some_and(|([x, _], _)| return (x - 500.0).abs() < 1e-6));
        assert!((ride.share() - 0.5).abs() < 1e-6);
        assert_eq!((ride.start(), ride.hold_at(0.5)), (Some([0.0, 0.0]), Some(3)));
        ride.is_held = false;
        ride.go(30.0);
        assert!(ride.place().is_some_and(|([x, _], _)| return x > 500.0 && x < 515.0), "a window that stood still is no hurry");
    }

    #[test]
    fn it_looks_around_a_corner_before_it_is_there()
    {
        let mut ride = ride(&[&[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]]]);
        ride.hold_at(0.48);
        assert!(ride.place().and_then(|(_, forward)| return forward).is_some_and(|[x, y]| return x > 0.1 && y > 0.5));
    }
}
