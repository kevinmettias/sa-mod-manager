//! What of the world is drawn for a picture: only what can be seen in it and is large enough
//! to be made out, and of far things the simple versions.

use crate::camera::{Seen, along, minus};
use crate::plan::{COARSE, Kind, Plan, Thing};

/// What reaches less far than so many points on the picture is left out.
const LEAST_POINTS: f32 = 1.3;
/// A thing with a simple version is drawn itself when it reaches further than this.
const ITSELF: f32 = 26.0;
/// A block is drawn itself where what its simple version lacks would be larger than this.
const MISSED: f32 = 2.0;
/// Set in the number of a thing that gives way to all that stands at the same place.
pub(crate) const BEHIND: u32 = 1 << 31;

/// What is drawn: the things of a body after each other.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Chosen
{
    /// The numbers of the things.
    pub(crate) things: Vec<u32>,
    /// A body, with the first of its things and how many there are.
    pub(crate) bodies: Vec<(u32, u32, u32)>,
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
            return match thing.kind
            {
                Kind::Itself { simple } => (size >= ITSELF || !simple.is_some_and(is_readable)).then_some(0),
                // Farther away there is nothing it has to give way to.
                Kind::Simple => Some(if size >= ITSELF { BEHIND } else { 0 }),
                Kind::Block { simple } => (distance < missed_within || !is_readable(simple)).then_some(0),
                Kind::SimpleBlock { block } => (distance >= missed_within || !is_readable(block)).then_some(0),
            };
        });
    }

    /// What throws a shadow into a region: all whose ball `is_touched` lets through.
    pub(crate) fn throwing(&self, is_touched: impl Fn([f32; 3], f32) -> bool, is_there: impl Fn(u32) -> bool) -> Chosen
    {
        return self.chosen(|thing| {
            let throws = match thing.kind
            {
                Kind::Itself { .. } => true,
                Kind::Simple | Kind::Block { .. } => false,
                // What it lacks would hardly throw one.
                Kind::SimpleBlock { .. } => true,
            };
            return (throws && is_there(thing.body) && is_touched(thing.middle, thing.reach)).then_some(0);
        });
    }

    /// The things that `takes` lets through, with what it adds to their numbers.
    fn chosen(&self, takes: impl Fn(&Thing) -> Option<u32>) -> Chosen
    {
        let mut taken: Vec<(u32, u32)> = (0..).zip(&self.things).filter_map(|(number, thing)| return Some((thing.body, takes(thing)? | number))).collect();
        taken.sort_unstable();
        let mut chosen = Chosen::default();
        for (body, thing) in taken
        {
            match chosen.bodies.last_mut()
            {
                Some((last, _, count)) if *last == body => *count = count.saturating_add(1),
                _ => chosen.bodies.push((body, u32::try_from(chosen.things.len()).unwrap_or(u32::MAX), 1)),
            }
            chosen.things.push(thing);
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
        return Placed { model, place: [x, 0.0, 0.0], turn: [0.0, 0.0, 0.0, 1.0] };
    }

    /// A house of model 0 with a simple version of model 1, and two lamps of model 2.
    fn street() -> Plan
    {
        return Plan::of(&World { models: vec![model(20.0), model(20.0), model(1.0)], placed: vec![placed(0, 0.0), placed(2, 30.0), placed(2, 60.0)], far: vec![placed(1, 0.0)], ..World::default() });
    }

    fn seen_from(plan: &Plan, distance: f32, is_there: impl Fn(u32) -> bool) -> Chosen
    {
        let seen = Camera { target: [0.0; 3], distance, heading: 0.0, tilt: 0.5, open_to: None }.seen(1.0);
        return plan.seen(&seen, 1000.0, is_there);
    }

    #[test]
    fn close_by_a_thing_is_seen_itself_and_from_afar_its_simple_version()
    {
        let near = Chosen { things: vec![0, 3 | BEHIND, 1, 2], bodies: vec![(0, 0, 1), (1, 1, 1), (2, 2, 2)] };
        assert_eq!(seen_from(&street(), 200.0, |_| return true), near);
        let afar = Chosen { things: vec![3], bodies: vec![(1, 0, 1)] };
        assert_eq!(seen_from(&street(), 3000.0, |_| return true), afar, "the lamps are too small there, and it gives way to nothing");
    }

    #[test]
    fn what_is_not_read_yet_is_stood_in_for()
    {
        assert_eq!(seen_from(&street(), 200.0, |body| return body == 1).bodies, [(1, 0, 1)]);
        assert_eq!(seen_from(&street(), 3000.0, |body| return body != 1).bodies, [(0, 0, 1)], "without a simple version it is seen itself");
    }

    #[test]
    fn of_a_block_only_one_version_is_drawn_at_a_time()
    {
        let plan = Plan::of(&World { models: vec![model(20.0)], placed: vec![placed(0, 10.0)], ..World::default() });
        let bodies = |distance: f32, is_there: fn(u32) -> bool| return seen_from(&plan, distance, is_there).bodies;
        assert_eq!(bodies(200.0, |_| return true), [(0, 0, 1)]);
        assert_eq!(bodies(200.0, |body| return body == 1), [(1, 0, 1)], "it is not read yet");
        assert_eq!(bodies(5000.0, |_| return true), [(1, 0, 1)]);
    }

    #[test]
    fn a_shadow_is_thrown_once()
    {
        let chosen = street().throwing(|middle, _| return middle[0] < 40.0, |_| return true);
        assert_eq!(chosen.bodies, [(0, 0, 1), (2, 1, 1)], "not by the simple version as well");
        let blocks = Plan::of(&World { models: vec![model(20.0)], placed: vec![placed(0, 10.0)], ..World::default() });
        assert_eq!(blocks.throwing(|_, _| return true, |_| return true).bodies, [(1, 0, 1)]);
    }
}
