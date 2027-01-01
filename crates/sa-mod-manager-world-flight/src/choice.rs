//! What of the world is drawn for a picture: only what can be seen in it and is large enough
//! to be made out, and of far things the simple versions.

use crate::camera::{Seen, along, minus};
use crate::levels::{Levels, Sight};
use crate::plan::{COARSE, Kind, Plan, Thing};
use crate::simpler::{LEVELS, level_of};

/// What reaches less far than so many points on the picture is left out.
pub(crate) const LEAST_POINTS: f32 = 1.3;
/// A thing with a simple version is drawn itself when it reaches further than this.
const ITSELF: f32 = 26.0;
/// A block is drawn itself where what its simple version lacks would be larger than this.
const MISSED: f32 = 2.0;
/// Set in the number of a thing that gives way to all that stands at the same place.
pub(crate) const BEHIND: u32 = 1 << 31;
/// A simplified district can cut across a whole hillside, well outside
/// the three metres allowed for a single roof.
const DISTRICT: u32 = 1 << 30;
const DISTRICT_REACH: f32 = 350.0;

/// What is drawn: the things of a body after each other.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Chosen
{
    /// The numbers of the things.
    pub(crate) things: Vec<u32>,
    pub(crate) bodies: Vec<ChosenBody>,
}

/// Things that look alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChosenBody
{
    pub(crate) body: u32,
    /// Which version of it is drawn: 0 is the body itself.
    pub(crate) level: usize,
    /// The first of its things, and how many there are.
    pub(crate) first: u32,
    pub(crate) count: u32,
}

/// How far away one has to be until nothing is missed from the simple version of a block.
/// `points` is the height of the picture.
pub(crate) fn missed_within(seen: &Seen, points: f32) -> f32
{
    return COARSE * points / 2.0 / seen.reach[1] / MISSED;
}

impl Plan
{
    /// `points` is the height of the picture, and `is_there` says which bodies can be drawn.
    pub(crate) fn seen(&self, seen: &Seen, points: f32, is_there: impl Fn(u32) -> bool) -> Chosen
    {
        let scale = points / 2.0 / seen.reach[1];
        if let Some(levels) = &self.levels
        {
            return self.cut(levels, &Sight::of(seen, points), (|middle, reach| return seen.holds(middle, reach), is_there), |thing| {
                let away = minus(thing.middle, seen.eye);
                return thing.reach * scale / (along(away, away).sqrt() - thing.reach).max(seen.nearest);
            });
        }
        let missed_within = missed_within(seen, points);
        let distance = |thing: &Thing| {
            let away = minus(thing.middle, seen.eye);
            return (along(away, away).sqrt() - thing.reach).max(seen.nearest);
        };
        let thing_at = |number: u32| return self.things.get(usize::try_from(number).ok()?);
        return self.chosen(|thing| {
            if !is_there(thing.body) || !seen.holds(thing.middle, thing.reach)
            {
                return None;
            }
            let distance = distance(thing);
            let size = thing.reach * scale / distance;
            if size < LEAST_POINTS
            {
                return None;
            }
            let is_readable = |number: u32| return thing_at(number).is_some_and(|other| return is_there(other.body));
            let added = match thing.kind
            {
                Kind::Itself { simple } => (size >= ITSELF || !simple.is_some_and(is_readable)).then_some(0),
                // Farther away there is nothing it has to give way to.
                Kind::Simple if size < ITSELF => Some(0),
                Kind::Simple if thing.reach >= DISTRICT_REACH => Some(BEHIND | DISTRICT),
                Kind::Simple => Some(BEHIND),
                Kind::Block { simple } => (distance < missed_within || !is_readable(simple)).then_some(0),
                Kind::SimpleBlock { block } => (distance >= missed_within || !is_readable(block)).then_some(0),
                Kind::OfLevels => None,
            };
            return added.map(|added| return (added, level_of(size)));
        });
    }

    /// What throws a shadow into a region: all for whose ball `size_in` has a size there. That
    /// says how many points of the shadow it reaches. `seen` is who sees the shadow: of a world
    /// with levels what is drawn for them throws it.
    pub(crate) fn throwing(&self, (seen, points): (&Seen, f32), size_in: impl Fn([f32; 3], f32) -> Option<f32>, is_there: impl Fn(u32) -> bool) -> Chosen
    {
        if let Some(levels) = &self.levels
        {
            return self.cut(levels, &Sight::of(seen, points), (|middle, reach| return size_in(middle, reach).is_some(), is_there), |thing| return size_in(thing.middle, thing.reach).unwrap_or_default() * 2.0);
        }
        return self.chosen(|thing| {
            let throws = match thing.kind
            {
                Kind::Itself { .. } => true,
                Kind::Simple | Kind::Block { .. } => false,
                // What it lacks would hardly throw one.
                Kind::SimpleBlock { .. } => true,
                Kind::OfLevels => false,
            };
            // A shadow that lies elsewhere than its thing would fall onto that itself.
            let size = size_in(thing.middle, thing.reach).filter(|_| return throws && is_there(thing.body))?;
            return Some((0, level_of(size * 2.0)));
        });
    }

    /// What the levels of the world give for somebody, each in the version for its size.
    fn cut(&self, levels: &Levels, sight: &Sight, (sees, is_there): (impl Fn([f32; 3], f32) -> bool, impl Fn(u32) -> bool), size: impl Fn(&Thing) -> f32) -> Chosen
    {
        let mut taken: Vec<(u32, usize, u32)> = Vec::new();
        levels.cut(&self.things, sight, sees, is_there, |number, thing| taken.push((thing.body, level_of(size(thing)), number)));
        taken.sort_unstable();
        let mut chosen = Chosen { things: taken.iter().map(|(_, _, number)| return *number).collect(), bodies: Vec::new() };
        let mut first = 0_u32;
        for alike in taken.chunk_by(|(one, level, _), (other, other_level, _)| return one == other && level == other_level)
        {
            let count = u32::try_from(alike.len()).unwrap_or(u32::MAX);
            chosen.bodies.extend(alike.first().map(|(body, level, _)| return ChosenBody { body: *body, level: *level, first, count }));
            first = first.saturating_add(count);
        }
        return chosen;
    }

    /// The things that `takes` lets through, with what it adds to their numbers and the version
    /// in which they are drawn.
    fn chosen(&self, takes: impl Fn(&Thing) -> Option<(u32, usize)>) -> Chosen
    {
        let mut chosen = Chosen::default();
        let mut levels: [Vec<u32>; LEVELS] = Default::default();
        for alike in self.by_body.chunk_by(|(_, one), (_, other)| return one.body == other.body)
        {
            let Some((_, first)) = alike.first() else
            {
                continue;
            };
            for (number, thing) in alike
            {
                if let Some((things, added)) = takes(thing).and_then(|(added, level)| return Some((levels.get_mut(level)?, added)))
                {
                    things.push(added | number);
                }
            }
            for (level, things) in levels.iter_mut().enumerate().filter(|(_, things)| return !things.is_empty())
            {
                let [first_thing, count] = [chosen.things.len(), things.len()].map(|count| return u32::try_from(count).unwrap_or(u32::MAX));
                chosen.bodies.push(ChosenBody { body: first.body, level, first: first_thing, count });
                chosen.things.append(things);
            }
        }
        return chosen;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::camera::Camera;
    use sa_mod_manager_world_scene::{Model, Placed, World};

    fn model(reach: f32) -> Model
    {
        return Model { reach, ..Model::default() };
    }

    fn placed(model: u32, x: f32) -> Placed
    {
        return Placed { model, place: [x, 0.0, 0.0], ..Placed::default() };
    }

    /// A house of model 0 with a simple version of model 1, and two lamps of model 2.
    fn street() -> Plan
    {
        return Plan::of(&World { models: vec![model(20.0), model(20.0), model(1.0)], placed: vec![placed(0, 0.0), placed(2, 30.0), placed(2, 60.0)], far: vec![placed(1, 0.0)], ..World::default() });
    }

    fn from_above(distance: f32) -> Seen
    {
        return Camera { target: [0.0; 3], distance, heading: 0.0, tilt: 0.5, open_to: None }.seen(1.0);
    }

    fn seen_from(plan: &Plan, distance: f32, is_there: impl Fn(u32) -> bool) -> Chosen
    {
        return plan.seen(&from_above(distance), 1000.0, is_there);
    }

    #[test]
    fn of_a_world_with_levels_the_picture_and_the_shadows_show_the_same()
    {
        let linked = |model: u32, x: f32| return Placed { simple: Some(0), ..placed(model, x) };
        let world = World { models: vec![model(20.0), model(25.0), model(1.0)], placed: vec![linked(0, 0.0), linked(0, 30.0), placed(2, 5.0)], far: vec![Placed { gives_way: 300.0, ..placed(1, 15.0) }], ..World::default() };
        let plan = Plan::of(&world);
        let near = seen_from(&plan, 200.0, |_| return true);
        assert_eq!((near.things.as_slice(), told(&near)), ([0, 1, 2].as_slice(), vec![(0, 0, 0, 2), (2, 2, 2, 1)]));
        let afar = seen_from(&plan, 1500.0, |_| return true);
        assert_eq!(afar.things, [3], "one of them for both houses");
        let thrown = |distance: f32| return plan.throwing((&from_above(distance), 1000.0), |_, _| return Some(50.0), |_| return true).things;
        assert_eq!((thrown(200.0), thrown(1500.0)), (vec![0, 1, 2], vec![3]));
    }

    /// The bodies with their version, the first of their things and how many there are.
    fn told(chosen: &Chosen) -> Vec<(u32, usize, u32, u32)>
    {
        return chosen.bodies.iter().map(|ChosenBody { body, level, first, count }| return (*body, *level, *first, *count)).collect();
    }

    #[test]
    fn close_by_a_thing_is_seen_itself_and_from_afar_its_simple_version()
    {
        let near = seen_from(&street(), 200.0, |_| return true);
        assert_eq!(near.things, [0, 3 | BEHIND, 1, 2]);
        assert_eq!(told(&near), [(0, 0, 0, 1), (1, 0, 1, 1), (2, 2, 2, 2)], "the lamps are small, so they have fewer triangles");
        let afar = seen_from(&street(), 3000.0, |_| return true);
        assert_eq!((afar.things.as_slice(), told(&afar)), ([3].as_slice(), vec![(1, 2, 0, 1)]), "the lamps are too small there, and it gives way to nothing");
    }

    #[test]
    fn a_district_is_behind_the_detailed_terrain_and_casts_no_shadow()
    {
        let world = World { models: vec![model(800.0)], far: vec![placed(0, 0.0)], ..World::default() };
        let plan = Plan::of(&world);
        assert_eq!(seen_from(&plan, 400.0, |_| return true).things, [BEHIND | DISTRICT]);
        assert!(plan.throwing((&from_above(400.0), 1000.0), |_, _| return Some(1000.0), |_| return true).things.is_empty());
    }

    #[test]
    fn what_looks_alike_is_drawn_together_and_what_is_farther_away_in_a_simpler_version()
    {
        let world = World { models: vec![model(2.0)], placed: vec![placed(0, 0.0), placed(0, 900.0), placed(0, 5.0)], far: vec![placed(0, -9000.0)], ..World::default() };
        let chosen = seen_from(&Plan::of(&world), 60.0, |_| return true);
        assert_eq!(chosen.things.first().zip(chosen.things.get(1)), Some((&0, &2)));
        assert_eq!(told(&chosen).first(), Some(&(0, 1, 0, 2)));
    }

    #[test]
    fn what_is_not_read_yet_is_stood_in_for()
    {
        assert_eq!(told(&seen_from(&street(), 200.0, |body| return body == 1)), [(1, 0, 0, 1)]);
        assert_eq!(told(&seen_from(&street(), 3000.0, |body| return body != 1)), [(0, 2, 0, 1)], "without a simple version it is seen itself");
    }

    #[test]
    fn of_a_block_only_one_version_is_drawn_at_a_time()
    {
        let plan = Plan::of(&World { models: vec![model(20.0)], placed: vec![placed(0, 10.0)], ..World::default() });
        let bodies = |distance: f32, is_there: fn(u32) -> bool| return told(&seen_from(&plan, distance, is_there));
        assert_eq!(bodies(200.0, |_| return true), [(0, 0, 0, 1)]);
        assert_eq!(bodies(200.0, |body| return body == 1), [(1, 0, 0, 1)], "it is not read yet");
        assert_eq!(bodies(5000.0, |_| return true), [(1, 3, 0, 1)]);
    }

    #[test]
    fn a_shadow_is_thrown_once()
    {
        let chosen = street().throwing((&from_above(200.0), 1000.0), |middle, _| return (middle[0] < 40.0).then_some(10.0), |_| return true);
        assert_eq!(told(&chosen), [(0, 2, 0, 1), (2, 2, 1, 1)], "not by the simple version as well");
        let blocks = Plan::of(&World { models: vec![model(20.0)], placed: vec![placed(0, 10.0)], ..World::default() });
        assert_eq!(told(&blocks.throwing((&from_above(200.0), 1000.0), |_, _| return Some(100.0), |_| return true)), [(1, 0, 0, 1)]);
    }
}
