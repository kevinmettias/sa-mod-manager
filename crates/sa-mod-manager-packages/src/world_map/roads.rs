//! The roads of a game's world, and the way over them from one place to another.

use super::areas::is_inside;
use sa_mod_manager_foundation::at_once::each_of;
use super::route::distance;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Driving a one-way road the wrong way counts as this many times its length.
/// It is possible, and better than no way at all.
const AGAINST_TRAFFIC: f64 = 4.0;

/// So does a road through a closed area.
const THROUGH_CLOSED: f64 = 40.0;

/// How fast a road can be driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadKind
{
    Highway,
    Street,
    /// A narrow or unpaved way.
    Lane,
}

/// A piece of road from one crossing to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Road
{
    /// The numbers of the crossings at its ends.
    pub ends: [usize; 2],
    pub kind: RoadKind,
    /// It leads from its first end to its second only.
    pub is_one_way: bool,
    pub line: Vec<[f64; 2]>,
}

/// What a vehicle keeps up on its way, in units of the world a second. A unit
/// is a metre in the games that have roads here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speeds
{
    pub highway: f64,
    pub street: f64,
    pub lane: f64,
    /// Beside the roads, from the last one to the place itself.
    pub off_road: f64,
}

impl Speeds
{
    fn on(&self, kind: RoadKind) -> f64
    {
        return match kind
        {
            RoadKind::Highway => self.highway,
            RoadKind::Street => self.street,
            RoadKind::Lane => self.lane,
        };
    }
}

/// What the best way over the roads is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aim
{
    /// The fewest metres.
    Shortest,
    /// The least time, at the speeds the package gives each kind of road.
    #[default]
    Fastest,
}

mod way_left;

/// The way from one place to the next.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leg
{
    pub line: Vec<[f64; 2]>,
    /// The places of `line` that lie on roads: the first of them, and the one
    /// after the last. The same number twice when none does.
    pub on_road: [usize; 2],
    pub length: f64,
    /// How long it takes; nothing where no speed is known.
    pub seconds: Option<f64>,
}

impl Leg
{
    /// Straight ahead, as an aircraft goes.
    #[must_use]
    pub fn straight(from: [f64; 2], to: [f64; 2], speed: Option<f64>) -> Self
    {
        let length = distance(from, to);
        return Self {
            line: vec![from, to],
            on_road: [0, 0],
            length,
            seconds: speed.filter(|speed| return *speed > 0.0).map(|speed| return length / speed),
        };
    }
}

/// All roads a vehicle can get to, ready to be asked.
#[derive(Debug)]
pub struct RoadNetwork
{
    roads: Vec<MeasuredRoad>,
    /// The roads at each crossing.
    at_crossing: Vec<Vec<usize>>,
    speeds: Speeds,
}

#[derive(Debug)]
struct MeasuredRoad
{
    road: Road,
    /// How far each place of the line is from its start.
    along: Vec<f64>,
    /// The lowest and the highest numbers of its places: all of it lies between.
    bounds: [[f64; 2]; 2],
}

impl MeasuredRoad
{
    fn new(road: Road) -> Self
    {
        let mut length = 0.0;
        let mut before: Option<[f64; 2]> = None;
        let along = road
            .line
            .iter()
            .map(|place| {
                length += before.map_or(0.0, |before| return distance(before, *place));
                before = Some(*place);
                return length;
            })
            .collect();
        let least = |axis: usize| return road.line.iter().filter_map(|place| return place.get(axis).copied()).fold(f64::INFINITY, f64::min);
        let most = |axis: usize| return road.line.iter().filter_map(|place| return place.get(axis).copied()).fold(f64::NEG_INFINITY, f64::max);
        let bounds = [[least(0), least(1)], [most(0), most(1)]];
        return Self { road, along, bounds };
    }

    /// No part of the road is nearer to a place than this.
    fn at_least_from(&self, [x, y]: [f64; 2]) -> f64
    {
        let [[west, south], [east, north]] = self.bounds;
        return (west - x).max(x - east).max(0.0).hypot((south - y).max(y - north).max(0.0));
    }

    fn length(&self) -> f64
    {
        return self.along.last().copied().unwrap_or(0.0);
    }

    /// The places between two points of the line, given by how far along they are.
    fn part(&self, from: f64, to: f64) -> Vec<[f64; 2]>
    {
        let (low, high) = (from.min(to), from.max(to));
        let within = self.along.iter().zip(&self.road.line).filter(|(along, _)| return **along > low && **along < high);
        let mut part: Vec<[f64; 2]> = within.map(|(_, place)| return *place).collect();
        if from > to
        {
            part.reverse();
        }
        return part;
    }
}

/// Where a place joins the roads.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Access
{
    road: usize,
    /// How far along the road, from its first end.
    along: f64,
    point: [f64; 2],
    /// How far the place itself is from there.
    beside: f64,
}

/// The cheapest way from one place to every crossing.
struct Reach
{
    costs: Vec<f64>,
    /// The road by which each crossing is reached.
    by: Vec<Option<usize>>,
}

/// A crossing that can be reached, for a heap that gives the cheapest first.
#[derive(PartialEq)]
struct Reached
{
    cost: f64,
    crossing: usize,
}

impl Eq for Reached {}

impl PartialOrd for Reached
{
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering>
    {
        return Some(self.cmp(other));
    }
}

impl Ord for Reached
{
    fn cmp(&self, other: &Self) -> std::cmp::Ordering
    {
        return self.cost.total_cmp(&other.cost).then(self.crossing.cmp(&other.crossing));
    }
}

impl RoadNetwork
{
    /// The network of these roads. Those that no way joins to the largest part of
    /// it are left out: a vehicle does not get there by road.
    #[must_use]
    pub fn new(roads: Vec<Road>, speeds: Speeds) -> Self
    {
        let crossings = roads.iter().flat_map(|road| return road.ends).max().map_or(0, |last| return last.saturating_add(1));
        let groups = joined_groups(&roads, crossings);
        let mut sizes = vec![0usize; crossings];
        let group_of = |road: &Road| return groups.get(road.ends[0]).copied().unwrap_or(0);
        for road in &roads
        {
            if let Some(size) = sizes.get_mut(group_of(road))
            {
                *size = size.saturating_add(road.line.len());
            }
        }
        let largest = sizes.iter().enumerate().max_by_key(|(_, size)| return **size).map_or(0, |(group, _)| return group);
        let kept: Vec<MeasuredRoad> =
            roads.into_iter().filter(|road| return group_of(road) == largest).map(MeasuredRoad::new).collect();
        let mut at_crossing = vec![Vec::new(); crossings];
        for (index, measured) in kept.iter().enumerate()
        {
            let [first, second] = measured.road.ends;
            for end in if first == second { vec![first] } else { vec![first, second] }
            {
                if let Some(roads) = at_crossing.get_mut(end)
                {
                    roads.push(index);
                }
            }
        }
        return Self { roads: kept, at_crossing, speeds };
    }

    /// A finder of ways with this aim that keeps out of the closed areas.
    #[must_use]
    pub fn ways<'a>(&'a self, aim: Aim, closed: &[&[[f64; 2]]]) -> RoadWays<'a>
    {
        let is_closed = |measured: &MeasuredRoad| {
            return measured.road.line.iter().any(|place| return closed.iter().any(|outline| return is_inside(outline, *place)));
        };
        let costs = self
            .roads
            .iter()
            .map(|measured| {
                let metre = match aim
                {
                    Aim::Shortest => 1.0,
                    Aim::Fastest => 1.0 / self.speeds.on(measured.road.kind),
                };
                let ahead = if is_closed(measured) { metre * THROUGH_CLOSED } else { metre };
                return [ahead, if measured.road.is_one_way { ahead * AGAINST_TRAFFIC } else { ahead }];
            })
            .collect();
        let beside = match aim
        {
            Aim::Shortest => 1.0,
            Aim::Fastest => 1.0 / self.speeds.off_road,
        };
        return RoadWays { network: self, costs, beside };
    }

    /// Where a place joins the roads: at the point of all roads nearest to it.
    fn access(&self, place: [f64; 2]) -> Option<Access>
    {
        let mut nearest: Option<Access> = None;
        for (road, measured) in self.roads.iter().enumerate()
        {
            if nearest.is_some_and(|nearest| return measured.at_least_from(place) >= nearest.beside)
            {
                continue;
            }
            let starts = measured.road.line.iter().zip(&measured.along);
            for ((from, along), to) in starts.zip(measured.road.line.iter().skip(1))
            {
                let (point, share) = nearest_on(*from, *to, place);
                let beside = distance(point, place);
                if nearest.is_none_or(|nearest| return beside < nearest.beside)
                {
                    nearest = Some(Access { road, along: along + share * distance(*from, *to), point, beside });
                }
            }
        }
        return nearest;
    }
}

/// Ways over the roads with one aim.
pub struct RoadWays<'a>
{
    network: &'a RoadNetwork,
    /// What a metre of each road costs, ahead and back.
    costs: Vec<[f64; 2]>,
    /// What a metre beside the roads costs.
    beside: f64,
}

impl RoadWays<'_>
{
    /// What the way from each place to each other costs, only to be compared.
    /// A place without a way costs the most.
    #[must_use]
    pub fn costs_between(&self, places: &[[f64; 2]]) -> Vec<Vec<f64>>
    {
        let entered: Vec<([f64; 2], Option<Access>)> = each_of(places, |place| return (*place, self.network.access(*place)));
        return each_of(&entered, |(from, access)| {
            let reach = access.map(|access| return self.reach(access, None));
            let cost = |(to, target): &([f64; 2], Option<Access>)| {
                let (Some(start), Some(target), Some(reach)) = (access, target, &reach) else
                {
                    return distance(*from, *to) * self.beside;
                };
                if goes_straight(*from, *to, start, target)
                {
                    return distance(*from, *to) * self.beside;
                }
                let on_roads = self.last_road(reach, start, target).map_or(f64::MAX, |(cost, _)| return cost);
                return on_roads + (start.beside + target.beside) * self.beside;
            };
            return entered.iter().map(cost).collect();
        });
    }

    /// The way from one place to another. Straight ahead when the roads are
    /// farther away than the other place.
    #[must_use]
    pub fn leg(&self, from: [f64; 2], to: [f64; 2]) -> Leg
    {
        let off_road = Some(self.network.speeds.off_road);
        let accesses = self.network.access(from).zip(self.network.access(to));
        let Some((start, target)) = accesses.filter(|(start, target)| return !goes_straight(from, to, start, target)) else
        {
            return Leg::straight(from, to, off_road);
        };
        let reach = self.reach(start, Some(&target));
        let Some(parts) = self.parts_between(&reach, &start, &target) else
        {
            return Leg::straight(from, to, off_road);
        };
        let speeds = &self.network.speeds;
        let mut line = vec![from, start.point];
        let mut length = start.beside + target.beside;
        let mut seconds = length / speeds.off_road;
        for (road, part) in parts.iter().filter_map(|part| return Some((self.network.roads.get(part.road)?, part)))
        {
            line.extend(road.part(part.from, part.to));
            if part.is_to_end
            {
                line.extend(if part.to > part.from { road.road.line.last() } else { road.road.line.first() });
            }
            let metres = (part.to - part.from).abs();
            length += metres;
            seconds += metres / speeds.on(road.road.kind);
        }
        line.extend([target.point, to]);
        let on_road = [1, line.len().saturating_sub(1)];
        return Leg { line, on_road, length, seconds: Some(seconds) };
    }

    /// The cost of a part of a road, driven from one point along it to another.
    fn part_cost(&self, road: usize, from: f64, to: f64) -> f64
    {
        let [ahead, back] = self.costs.get(road).copied().unwrap_or([f64::MAX; 2]);
        return if to >= from { (to - from) * ahead } else { (from - to) * back };
    }

    /// What it costs to come to each crossing: to all of them, or until the road of
    /// `target` can be entered from both of its ends.
    fn reach(&self, start: Access, target: Option<&Access>) -> Reach
    {
        let mut wanted: Vec<usize> = target.and_then(|target| return self.network.roads.get(target.road)).map(|road| return road.road.ends.to_vec()).unwrap_or_default();
        let crossings = self.network.at_crossing.len();
        let mut reach = Reach { costs: vec![f64::INFINITY; crossings], by: vec![None; crossings] };
        let mut open = BinaryHeap::new();
        let arrive = |reach: &mut Reach, open: &mut BinaryHeap<Reverse<Reached>>, crossing: usize, cost: f64, road: usize| {
            if let (Some(known), Some(by)) = (reach.costs.get_mut(crossing), reach.by.get_mut(crossing))
                && cost < *known
            {
                *known = cost;
                *by = Some(road);
                open.push(Reverse(Reached { cost, crossing }));
            }
        };
        if let Some(measured) = self.network.roads.get(start.road)
        {
            let [first, second] = measured.road.ends;
            arrive(&mut reach, &mut open, first, self.part_cost(start.road, start.along, 0.0), start.road);
            arrive(&mut reach, &mut open, second, self.part_cost(start.road, start.along, measured.length()), start.road);
        }
        while let Some(Reverse(Reached { cost, crossing })) = open.pop()
        {
            if reach.costs.get(crossing).is_none_or(|known| return cost > *known)
            {
                continue;
            }
            if wanted.contains(&crossing)
            {
                wanted.retain(|end| return *end != crossing);
                if wanted.is_empty()
                {
                    break;
                }
            }
            for road in self.network.at_crossing.get(crossing).into_iter().flatten()
            {
                let Some(measured) = self.network.roads.get(*road) else
                {
                    continue;
                };
                let ([first, second], length) = (measured.road.ends, measured.length());
                if first == crossing
                {
                    arrive(&mut reach, &mut open, second, cost + self.part_cost(*road, 0.0, length), *road);
                }
                if second == crossing
                {
                    arrive(&mut reach, &mut open, first, cost + self.part_cost(*road, length, 0.0), *road);
                }
            }
        }
        return reach;
    }

    /// The cheapest way to drive the last road: its cost with all before it, and
    /// where that road is entered.
    fn last_road(&self, reach: &Reach, start: &Access, target: &Access) -> Option<(f64, Entry)>
    {
        let measured = self.network.roads.get(target.road)?;
        let [first, second] = measured.road.ends;
        let entered = |crossing: usize, along: f64| {
            let cost = reach.costs.get(crossing)? + self.part_cost(target.road, along, target.along);
            return Some((cost, Entry::Crossing { crossing, along })).filter(|(cost, _)| return cost.is_finite());
        };
        let same_road = (start.road == target.road)
            .then(|| return (self.part_cost(target.road, start.along, target.along), Entry::Start));
        let ways = [entered(first, 0.0), entered(second, measured.length()), same_road];
        return ways.into_iter().flatten().min_by(|(one, _), (other, _)| return one.total_cmp(other));
    }

    /// The parts of roads from the start to the target, in the order they are driven.
    fn parts_between(&self, reach: &Reach, start: &Access, target: &Access) -> Option<Vec<Part>>
    {
        let (_, entry) = self.last_road(reach, start, target)?;
        let (mut crossing, along) = match entry
        {
            Entry::Start =>
            {
                return Some(vec![Part { road: target.road, from: start.along, to: target.along, is_to_end: false }]);
            }
            Entry::Crossing { crossing, along } => (crossing, along),
        };
        let mut parts = vec![Part { road: target.road, from: along, to: target.along, is_to_end: false }];
        // Every step goes to a cheaper crossing, so there are no more than crossings.
        for _ in 0..=self.network.at_crossing.len()
        {
            let cost = reach.costs.get(crossing).copied()?;
            let road = reach.by.get(crossing).copied().flatten()?;
            let measured = self.network.roads.get(road)?;
            let ([first, second], length) = (measured.road.ends, measured.length());
            if road == start.road
            {
                // The first road is left at this end, when nothing cheaper led here.
                let ends = [(first, 0.0), (second, length)];
                let left = ends.into_iter().find(|(end, along)| {
                    return *end == crossing && same(self.part_cost(road, start.along, *along), cost);
                });
                if let Some((_, along)) = left
                {
                    parts.push(Part { road, from: start.along, to: along, is_to_end: true });
                    parts.reverse();
                    return Some(parts);
                }
            }
            let (before, from, to) = if second == crossing && (first != crossing) { (first, 0.0, length) } else { (second, length, 0.0) };
            parts.push(Part { road, from, to, is_to_end: true });
            crossing = before;
        }
        return None;
    }
}

/// Where the last road of a way is entered.
#[derive(Clone, Copy)]
enum Entry
{
    /// The way starts on that road.
    Start,
    Crossing
    {
        crossing: usize,
        along: f64,
    },
}

/// A part of one road, from a point along it to another.
struct Part
{
    road: usize,
    from: f64,
    to: f64,
    /// It goes on to the end of the road, which is then a place of the line.
    is_to_end: bool,
}

fn same(one: f64, other: f64) -> bool
{
    return (one - other).abs() <= 1e-9 * one.abs().max(1.0);
}

/// Whether the other place is no farther away than the roads are.
fn goes_straight(from: [f64; 2], to: [f64; 2], start: &Access, target: &Access) -> bool
{
    return distance(from, to) <= start.beside + target.beside;
}

/// The point of a straight line nearest to a place, and how far along it is, 0 to 1.
fn nearest_on([x, y]: [f64; 2], [to_x, to_y]: [f64; 2], [at_x, at_y]: [f64; 2]) -> ([f64; 2], f64)
{
    let (across, along) = (to_x - x, to_y - y);
    let square = across * across + along * along;
    let share = if square > 0.0 { (((at_x - x) * across + (at_y - y) * along) / square).clamp(0.0, 1.0) } else { 0.0 };
    return ([x + share * across, y + share * along], share);
}

/// For each crossing a number that all crossings joined to it have as well.
fn joined_groups(roads: &[Road], crossings: usize) -> Vec<usize>
{
    let mut neighbours = vec![Vec::new(); crossings];
    for road in roads
    {
        let [first, second] = road.ends;
        for (from, to) in [(first, second), (second, first)]
        {
            if let Some(neighbours) = neighbours.get_mut(from)
            {
                neighbours.push(to);
            }
        }
    }
    let mut groups: Vec<Option<usize>> = vec![None; crossings];
    for start in 0..crossings
    {
        let mut open = vec![start];
        while let Some(crossing) = open.pop()
        {
            if let Some(group) = groups.get_mut(crossing).filter(|group| return group.is_none())
            {
                *group = Some(start);
                open.extend(neighbours.get(crossing).into_iter().flatten());
            }
        }
    }
    return groups.into_iter().map(|group| return group.unwrap_or(0)).collect();
}

#[cfg(test)]
mod tests;
