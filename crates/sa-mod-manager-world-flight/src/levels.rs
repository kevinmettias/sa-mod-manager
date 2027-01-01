//! A world whose things name the simple versions that stand for them, and those simpler ones
//! in turn. At the top are a few sheets that each stand for a part of the land, and at the
//! bottom every house and lamp. What is drawn is one cut through that: going down from the top,
//! a simple version gives way to all that it stands for as soon as one is near enough to it and
//! all of that can be drawn. So nothing is there twice, and nothing is missing meanwhile.

use std::collections::BTreeMap;

use crate::camera::{Seen, along, minus};
use crate::choice::LEAST_POINTS;
use crate::plan::Thing;

/// A game says from how near a thing is seen itself. That holds for the pictures it was made
/// for, of some 720 points that open by 50 degrees: a metre that is a metre away has so many
/// points there. In a finer picture one sees the difference from farther away.
const SCALE_OF_GAMES: f32 = 772.0;
/// A game hides the change to the things themselves behind its traffic and its mist, and nobody
/// stands still in front of it. Here somebody does, so they are seen from so many times as far.
const SHARPER: f32 = 1.6;
/// A thing itself is only read when it reaches so many points. A smaller one is drawn as long as
/// it is there, but there are some hundred thousand crates and bushes around any place, and the
/// textures of a few streets of them would take all the room.
const WORTH_READING: f32 = 4.0;
/// What a simple version stands for is read right after it, as if it were so much farther away.
const AFTER: f32 = 1.0;
/// What stands at the top is looked through by squares of so many metres.
const SQUARE: f32 = 250.0;

/// From where one looks, and how many points a metre has that is a metre away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sight
{
    pub(crate) eye: [f32; 3],
    pub(crate) scale: f32,
}

impl Sight
{
    /// `points` is the height of the picture.
    pub(crate) fn of(seen: &Seen, points: f32) -> Self
    {
        return Self { eye: seen.eye, scale: points / 2.0 / seen.reach[1] };
    }

    /// How far away the nearest part of a ball is, or a little when one is in it.
    fn distance(&self, middle: [f32; 3], reach: f32) -> f32
    {
        let away = minus(middle, self.eye);
        return (along(away, away).sqrt() - reach).max(0.05);
    }

    fn is_made_out(&self, middle: [f32; 3], (around, reach): (f32, f32)) -> bool
    {
        return self.points(middle, (around, reach)) >= LEAST_POINTS;
    }

    /// How many points something reaches that lies within a ball.
    fn points(&self, middle: [f32; 3], (around, reach): (f32, f32)) -> f32
    {
        return reach * self.scale / self.distance(middle, around);
    }

    /// Whether what is wanted from there is nearly the same.
    pub(crate) fn is_like(&self, other: &Self) -> bool
    {
        let away = minus(self.eye, other.eye);
        let small = (self.eye[2].abs() * 0.03).max(8.0);
        return along(away, away) < small * small && (self.scale - other.scale).abs() < self.scale * 0.01;
    }
}

/// The things of a square that no simple version stands for.
struct Square
{
    middle: [f32; 3],
    /// How far all of them reach from there, and how far the largest one does by itself.
    around: f32,
    largest: f32,
    things: Vec<u32>,
}

pub(crate) struct Levels
{
    /// What each thing stands for, all after each other, and where that of each thing begins.
    children: Vec<u32>,
    starts: Vec<usize>,
    /// How far each thing reaches from its middle together with all that it stands for.
    around: Vec<f32>,
    /// How many levels lie below each thing.
    height: Vec<u8>,
    squares: Vec<Square>,
}

fn place_of(number: u32) -> usize
{
    return usize::try_from(number).unwrap_or(usize::MAX);
}

impl Levels
{
    /// `simple` has for each thing the number of the one that stands for it.
    pub(crate) fn of(things: &[Thing], simple: &[Option<u32>]) -> Self
    {
        let mut starts = vec![0_usize; things.len().saturating_add(1)];
        for parent in simple.iter().flatten()
        {
            if let Some(count) = starts.get_mut(place_of(*parent).saturating_add(1))
            {
                *count = count.saturating_add(1);
            }
        }
        let mut sum = 0_usize;
        for start in &mut starts
        {
            sum = sum.saturating_add(*start);
            *start = sum;
        }
        let mut next = starts.clone();
        let mut children = vec![0; sum];
        for (number, parent) in (0..).zip(simple)
        {
            if let Some(at) = parent.and_then(|parent| return next.get_mut(place_of(parent)))
            {
                if let Some(child) = children.get_mut(*at)
                {
                    *child = number;
                }
                *at = at.saturating_add(1);
            }
        }
        let mut levels = Self { children, starts, around: things.iter().map(|thing| return thing.reach).collect(), height: vec![0; things.len()], squares: Vec::new() };
        levels.measure(things, simple);
        levels.squares = levels.in_squares(things, simple);
        return levels;
    }

    /// Everything hands what it reaches on to the one that stands for it, those at the bottom
    /// first.
    fn measure(&mut self, things: &[Thing], simple: &[Option<u32>])
    {
        let mut left: Vec<usize> = (0..things.len()).map(|number| return self.children_of(number).len()).collect();
        let mut ready: Vec<usize> = left.iter().enumerate().filter(|(_, count)| return **count == 0).map(|(number, _)| return number).collect();
        while let Some(number) = ready.pop()
        {
            let Some(parent) = simple.get(number).copied().flatten().map(place_of) else
            {
                continue;
            };
            let (Some(own), Some(above)) = (things.get(number), things.get(parent)) else
            {
                continue;
            };
            let away = minus(own.middle, above.middle);
            let reach = along(away, away).sqrt() + self.around.get(number).copied().unwrap_or_default();
            let height = self.height.get(number).copied().unwrap_or_default().saturating_add(1);
            if let (Some(around), Some(above), Some(left)) = (self.around.get_mut(parent), self.height.get_mut(parent), left.get_mut(parent))
            {
                *around = around.max(reach);
                *above = height.max(*above);
                *left = left.saturating_sub(1);
                if *left == 0
                {
                    ready.push(parent);
                }
            }
        }
    }

    fn in_squares(&self, things: &[Thing], simple: &[Option<u32>]) -> Vec<Square>
    {
        let mut squares: BTreeMap<[i32; 2], Vec<u32>> = BTreeMap::new();
        for ((number, thing), _) in (0..).zip(things).zip(simple).filter(|(_, parent)| return parent.is_none())
        {
            // cast: allow a world is some kilometres wide
            let square = [thing.middle[0], thing.middle[1]].map(|side| return (side / SQUARE).floor() as i32);
            squares.entry(square).or_default().push(number);
        }
        let of_both = |[a, b, c]: [f32; 3], [d, e, f]: [f32; 3], one: fn(f32, f32) -> f32| return [one(a, d), one(b, e), one(c, f)];
        let of_things = |numbers: Vec<u32>| {
            let balls = || return numbers.iter().filter_map(|number| return things.get(place_of(*number)).zip(self.around.get(place_of(*number)))).map(|(thing, around)| return (thing.middle, *around));
            let (least, most) = balls().fold(([f32::MAX; 3], [f32::MIN; 3]), |(least, most), (middle, _)| {
                return (of_both(least, middle, f32::min), of_both(most, middle, f32::max));
            });
            let middle = of_both(least, most, f32::midpoint);
            let around = balls().map(|(own, around)| {
                let away = minus(own, middle);
                return along(away, away).sqrt() + around;
            });
            return Square { middle, around: around.fold(0.0, f32::max), largest: balls().map(|(_, around)| return around).fold(0.0, f32::max), things: numbers.clone() };
        };
        return squares.into_values().map(of_things).collect();
    }

    fn children_of(&self, number: usize) -> &[u32]
    {
        let range = self.starts.get(number).copied().zip(self.starts.get(number.saturating_add(1)).copied());
        return range.and_then(|(start, end)| return self.children.get(start..end)).unwrap_or_default();
    }

    /// How many levels lie below a thing: none for a thing itself.
    pub(crate) fn height_of(&self, number: usize) -> u8
    {
        return self.height.get(number).copied().unwrap_or_default();
    }

    /// Whether one is near enough to a simple version to see what it stands for.
    fn gives_way(&self, number: usize, thing: &Thing, sight: &Sight) -> bool
    {
        let sharper = if self.height_of(number) == 1 { SHARPER } else { 1.0 };
        let near = thing.placed.gives_way.max(thing.reach) * sharper * sight.scale / SCALE_OF_GAMES;
        return sight.distance(thing.middle, thing.reach) < near;
    }

    /// Whether a thing is read for somebody: a simple version as soon as it can be made out.
    fn is_worth_reading(&self, number: usize, thing: &Thing, sight: &Sight) -> bool
    {
        let around = self.around.get(number).copied().unwrap_or(thing.reach);
        let least = if thing.is_simple { LEAST_POINTS } else { WORTH_READING };
        return sight.points(thing.middle, (around, around)) >= least;
    }

    /// Hand over what is drawn from somewhere. `sees` says whether a part of a ball counts,
    /// and `is_there` which bodies can be drawn.
    pub(crate) fn cut(&self, things: &[Thing], sight: &Sight, sees: impl Fn([f32; 3], f32) -> bool, is_there: impl Fn(u32) -> bool, mut take: impl FnMut(u32, &Thing))
    {
        // Nobody waits for what is not read.
        let is_ready = |number: &u32| {
            let at = place_of(*number);
            return things.get(at).is_none_or(|thing| return is_there(thing.body) || !self.is_worth_reading(at, thing, sight));
        };
        let mut left: Vec<u32> = Vec::new();
        for square in self.squares.iter().filter(|square| return sight.is_made_out(square.middle, (square.around, square.largest)) && sees(square.middle, square.around))
        {
            left.extend_from_slice(&square.things);
            while let Some(number) = left.pop()
            {
                let at = place_of(number);
                let Some((thing, around)) = things.get(at).zip(self.around.get(at).copied()) else
                {
                    continue;
                };
                if !sight.is_made_out(thing.middle, (around, around)) || !sees(thing.middle, around)
                {
                    continue;
                }
                let children = self.children_of(at);
                let is_here = is_there(thing.body);
                // Without the simple version whatever of the others is there is better than nothing.
                if !children.is_empty() && (!is_here || (self.gives_way(at, thing, sight) && children.iter().all(is_ready)))
                {
                    left.extend_from_slice(children);
                }
                else if is_here && sight.is_made_out(thing.middle, (thing.reach, thing.reach)) && sees(thing.middle, thing.reach)
                {
                    take(number, thing);
                }
            }
        }
    }

    /// How far away each body is of which something is drawn from somewhere, or stands in for
    /// it until that is there. All others have `f32::MAX`. What a simple version stands for is as
    /// near as that itself: it only gives way to all of them. Whichever way one looks is the
    /// same: turning around takes no time.
    pub(crate) fn wanted(&self, things: &[Thing], sight: &Sight, bodies: usize) -> Vec<f32>
    {
        let mut distances = vec![f32::MAX; bodies];
        // Each with the distance of what stands for it.
        let mut left: Vec<(u32, f32)> = Vec::new();
        for square in self.squares.iter().filter(|square| return sight.is_made_out(square.middle, (square.around, square.largest)))
        {
            left.extend(square.things.iter().map(|number| return (*number, f32::MAX)));
            while let Some((number, above)) = left.pop()
            {
                let at = place_of(number);
                let Some((thing, around)) = things.get(at).zip(self.around.get(at).copied()).filter(|(thing, _)| return self.is_worth_reading(at, thing, sight)) else
                {
                    continue;
                };
                let own = above.min(sight.distance(thing.middle, around));
                if let Some(distance) = distances.get_mut(place_of(thing.body))
                {
                    *distance = distance.min(own);
                }
                if self.gives_way(at, thing, sight)
                {
                    left.extend(self.children_of(at).iter().map(|child| return (*child, own + AFTER)));
                }
            }
        }
        return distances;
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::plan::Plan;
    use sa_mod_manager_world_scene::{Model, Placed, World};

    /// A district (body 5) for two blocks (3 and 4); the first block for two houses (0 and 1),
    /// the second for one (2). A tree (6) has nothing that stands for it.
    fn town() -> Plan
    {
        let model = |reach: f32| return Model { reach, ..Model::default() };
        let at = |model: u32, x: f32, simple: Option<u32>, gives_way: f32| return Placed { model, place: [x, 0.0, 0.0], simple, gives_way: if gives_way < 500.0 { gives_way / SHARPER } else { gives_way }, ..Placed::default() };
        return Plan::of(&World {
            models: [10.0, 10.0, 10.0, 30.0, 30.0, 300.0, 5.0].map(model).to_vec(),
            placed: vec![at(0, 0.0, Some(0), 0.0), at(1, 30.0, Some(0), 0.0), at(2, 400.0, Some(1), 0.0), at(6, 100.0, None, 0.0)],
            far: vec![at(3, 15.0, Some(2), 150.0), at(4, 400.0, Some(2), 150.0), at(5, 200.0, None, 1000.0)],
            ..World::default()
        });
    }

    fn drawn(plan: &Plan, x: f32, height: f32, is_there: impl Fn(u32) -> bool) -> Vec<u32>
    {
        let sight = Sight { eye: [x, 0.0, height], scale: SCALE_OF_GAMES };
        let mut bodies = Vec::new();
        plan.levels.as_ref().expect("its things are linked").cut(&plan.things, &sight, |_, _| return true, is_there, |_, thing| bodies.push(thing.body));
        bodies.sort_unstable();
        return bodies;
    }

    #[test]
    fn each_part_of_the_world_is_drawn_in_the_level_that_is_near_enough()
    {
        let plan = town();
        assert_eq!(drawn(&plan, 0.0, 100.0, |_| return true), [0, 1, 4, 6], "the houses here, and the block over there");
        assert_eq!(drawn(&plan, 200.0, 900.0, |_| return true), [3, 4, 6]);
        assert_eq!(drawn(&plan, 200.0, 2500.0, |_| return true), [5, 6]);
        assert_eq!(drawn(&plan, 200.0, 4000.0, |_| return true), [5], "the tree is too small from there");
    }

    #[test]
    fn a_simple_version_stays_until_all_that_it_stands_for_is_there()
    {
        let plan = town();
        assert_eq!(drawn(&plan, 0.0, 100.0, |body| return body != 1), [3, 4, 6]);
        assert_eq!(drawn(&plan, 0.0, 100.0, |body| return body != 3), [4, 5, 6].map(|body| return if body == 5 { 5 } else { body }).into_iter().filter(|body| return *body != 4).collect::<Vec<_>>(), "the whole district, as one of its blocks is missing");
        assert_eq!(drawn(&plan, 0.0, 100.0, |body| return body == 0), [0], "what there is, when nothing stands for it");
        assert!(drawn(&plan, 0.0, 100.0, |_| return false).is_empty());
    }

    #[test]
    fn nobody_waits_for_what_is_too_small_to_be_made_out()
    {
        let model = |reach: f32| return Model { reach, ..Model::default() };
        let at = |model: u32, x: f32, simple: Option<u32>| return Placed { model, place: [x, 0.0, 0.0], simple, gives_way: 300.0, ..Placed::default() };
        // A house with its door bell, which is never read from up here.
        let plan = Plan::of(&World { models: vec![model(20.0), model(0.1), model(25.0)], placed: vec![at(0, 0.0, Some(0)), at(1, 5.0, Some(0))], far: vec![at(2, 0.0, None)], ..World::default() });
        assert_eq!(drawn(&plan, 0.0, 250.0, |body| return body != 1), [0]);
        assert_eq!(drawn(&plan, 0.0, 15.0, |body| return body != 1), [2], "from here it is missed");
    }

    #[test]
    fn what_will_be_drawn_and_what_stands_in_for_it_is_wanted()
    {
        let plan = town();
        let wanted = |x: f32, height: f32| {
            let distances = plan.levels.as_ref().expect("linked").wanted(&plan.things, &Sight { eye: [x, 0.0, height], scale: SCALE_OF_GAMES }, plan.bodies.len());
            return (0..).zip(distances).filter(|(_, distance)| return *distance < f32::MAX).map(|(body, _)| return body).collect::<Vec<u32>>();
        };
        assert_eq!(wanted(0.0, 100.0), [0, 1, 3, 4, 5, 6]);
        assert_eq!(wanted(200.0, 2500.0), [5], "a tree so far away is not worth it");
        // The houses are wanted as much as their block, also the one at its far end.
        let near = Sight { eye: [-30.0, 0.0, 20.0], scale: SCALE_OF_GAMES };
        let distances = plan.levels.as_ref().expect("linked").wanted(&plan.things, &near, plan.bodies.len());
        assert!(distances[0] <= distances[3] + AFTER && (distances[0] - distances[1]).abs() < 0.01, "{distances:?}");
        assert!(distances[5] < distances[3] && distances[3] < distances[0], "{distances:?}");
    }

    #[test]
    fn a_simple_version_reaches_as_far_as_what_it_stands_for()
    {
        let plan = town();
        let levels = plan.levels.as_ref().expect("linked");
        assert_eq!([0, 4, 6].map(|thing| return levels.height_of(thing)), [0, 1, 2]);
        assert!((levels.around[4] - 30.0).abs() < 0.01 && (levels.around[6] - 300.0).abs() < 0.01);
        let near = Sight { eye: [0.0, 0.0, 1000.0], scale: 700.0 };
        assert!(near.is_like(&Sight { eye: [20.0, 0.0, 1000.0], scale: 700.0 }) && !near.is_like(&Sight { eye: [60.0, 0.0, 1000.0], scale: 700.0 }));
    }
}
