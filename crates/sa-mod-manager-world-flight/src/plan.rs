//! How a world is taken apart: which shapes are drawn as one, where they stand, and which of
//! them are read together.
//!
//! Most games have simple versions of large things for a look from afar. These are read first
//! and stay, and the things themselves come and go with the place that is looked at. A game
//! without them has a city of some hundred thousand small pieces, each of which stands there
//! once. There the pieces of a block are drawn as one, and the simple version of a block is
//! the same without its small pieces and small triangles. And in some games every thing names
//! its simple version, which can have a simpler one again: see `levels`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use sa_mod_manager_world_scene::{Model, Placed, World};

use crate::levels::Levels;

/// A block is so many metres wide.
const BLOCK: f32 = 160.0;
/// Triangles that are smaller than this are left out of a block that is seen itself.
const FINE: f32 = 0.06;
/// What is left out of its simple version: smaller triangles, and things that reach less far.
pub(crate) const COARSE: f32 = 1.3;
const COARSE_REACH: f32 = 2.4;
/// Where a set stands is known by so many of its things.
const PLACES_OF_A_SET: usize = 48;
/// Of a world with levels so many models that stand near each other are read together. One that
/// stands at many places is read with a few others like it: each of them can be far away from
/// wherever somebody looks.
const TOGETHER: usize = 24;
const TOGETHER_EVERYWHERE: usize = 6;
const MANY_PLACES: usize = 12;
/// How large the squares are by which what is near each other is found, and how often they are
/// doubled for the largest one that is still near: half a kilometre.
const NEIGHBOURS: f32 = 64.0;
const DOUBLED: u32 = 3;

/// Something that is drawn as one: a model of the world, or the pieces of a block.
#[derive(Clone, Debug)]
pub(crate) struct Body
{
    /// The models it is made of. In a block each has its place in the world.
    pub(crate) pieces: Vec<(u32, Option<Placed>)>,
    /// Triangles that are smaller than this are left out.
    pub(crate) least: f32,
}

/// Where a body stands.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Thing
{
    pub(crate) body: u32,
    pub(crate) placed: Placed,
    pub(crate) middle: [f32; 3],
    pub(crate) reach: f32,
    pub(crate) kind: Kind,
    /// It is one of the simple versions of the world.
    pub(crate) is_simple: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind
{
    /// A thing itself, with the number of its simple version when it has one.
    Itself { simple: Option<u32> },
    /// A simple version that a game has. It can have what the thing itself lacks.
    Simple,
    /// A block itself, with the number of its simple version.
    Block { simple: u32 },
    /// The simple version of a block. It is drawn only where the block itself is not.
    SimpleBlock { block: u32 },
    /// What the levels of the world say about.
    OfLevels,
}

/// Bodies whose textures are in the same places. They are read one after the other.
#[derive(Clone, Debug)]
pub(crate) struct Set
{
    pub(crate) bodies: Vec<u32>,
    /// The places of the textures, set apart by blanks.
    pub(crate) textures: String,
    /// Where some of its things stand.
    pub(crate) places: Vec<[f32; 2]>,
    /// It is seen from afar, so it is read first and stays.
    pub(crate) is_lasting: bool,
}

pub(crate) struct Plan
{
    pub(crate) bodies: Vec<Body>,
    pub(crate) things: Vec<Thing>,
    /// The same with their numbers, those of a body after each other. For every picture all of
    /// them are looked through, and what is drawn has to be in this order.
    pub(crate) by_body: Vec<(u32, Thing)>,
    pub(crate) sets: Vec<Set>,
    /// Its blocks are seen themselves only from close by.
    pub(crate) is_in_blocks: bool,
    /// Which thing stands for which, when they say so themselves.
    pub(crate) levels: Option<Levels>,
}

fn number(count: usize) -> u32
{
    return u32::try_from(count).unwrap_or(u32::MAX);
}

fn model_of<'w>(world: &'w World, placed: &Placed) -> Option<&'w Model>
{
    return world.models.get(usize::try_from(placed.model).ok()?);
}

impl Plan
{
    pub(crate) fn of(world: &World) -> Self
    {
        if world.is_linked()
        {
            return Self::in_levels(world);
        }
        let mut plan = if world.far.is_empty() { Self::in_blocks(world) } else { Self::as_it_is(world) };
        plan.by_body = (0..).zip(plan.things.iter().copied()).collect();
        plan.by_body.sort_by_key(|(_, thing)| return thing.body);
        return plan;
    }

    /// Each model is a body, and what stands for what is known.
    fn in_levels(world: &World) -> Self
    {
        let first_simple = number(world.placed.len());
        let all = || return world.placed.iter().chain(&world.far);
        let is_simple = |at: usize| return at >= world.placed.len();
        let things: Vec<Thing> = all().enumerate().map(|(at, placed)| return Thing { is_simple: is_simple(at), ..thing_of(world, placed, Kind::OfLevels) }).collect();
        let simple: Vec<Option<u32>> = all().map(|placed| return placed.simple.map(|simple| return first_simple.saturating_add(simple))).collect();
        let bodies = (0..number(world.models.len())).map(|model| return Body { pieces: vec![(model, None)], least: 0.0 }).collect();
        let levels = Levels::of(&things, &simple);
        return Self { bodies, sets: Self::sets_nearby(world, &things), things, by_body: Vec::new(), is_in_blocks: false, levels: Some(levels) };
    }

    /// The models of a world with levels in sets of those that stand near each other. The
    /// simplest versions, which nothing else stands for, are there from the beginning.
    fn sets_nearby(world: &World, things: &[Thing]) -> Vec<Set>
    {
        let mut standing: BTreeMap<u32, Vec<[f32; 2]>> = BTreeMap::new();
        for thing in things
        {
            standing.entry(thing.body).or_default().push([thing.middle[0], thing.middle[1]]);
        }
        let simplest: BTreeSet<u32> = world.far.iter().filter(|placed| return placed.simple.is_none()).map(|placed| return placed.model).collect();
        let simple: BTreeSet<u32> = world.far.iter().map(|placed| return placed.model).collect();
        // What is of one kind, and where its first thing stands.
        let mut sorted: Vec<((u8, bool, u64), u32)> = standing
            .iter()
            .map(|(body, places)| {
                let kind = if simplest.contains(body) { 0 } else if simple.contains(body) { 1 } else { 2 };
                let first = places.first().copied().unwrap_or_default();
                return ((kind, places.len() >= MANY_PLACES, along_a_z(first)), *body);
            })
            .collect();
        sorted.sort_unstable();
        let mut sets = Vec::new();
        let square = |order: u64| return order >> (DOUBLED * 2);
        for alike in sorted.chunk_by(|((one, many, here), _), ((other, many_too, there), _)| return one == other && many == many_too && square(*here) == square(*there))
        {
            let Some(((kind, is_everywhere, _), _)) = alike.first().copied() else
            {
                continue;
            };
            for some in alike.chunks(if is_everywhere { TOGETHER_EVERYWHERE } else { TOGETHER })
            {
                let bodies: Vec<u32> = some.iter().map(|(_, body)| return *body).collect();
                let textures: BTreeSet<&str> = bodies.iter().filter_map(|body| return world.models.get(usize::try_from(*body).ok()?)).flat_map(|model| return model.textures.split(' ')).filter(|place| return !place.is_empty()).collect();
                let places = bodies.iter().filter_map(|body| return standing.get(body)?.first().copied()).collect();
                sets.push(Set { bodies, textures: textures.into_iter().collect::<Vec<_>>().join(" "), places, is_lasting: kind == 0 });
            }
        }
        return sets;
    }

    fn as_it_is(world: &World) -> Self
    {
        // A simple version stands where the thing itself does.
        let key = |placed: &Placed| {
            // cast: allow a place is some thousand metres away
            return placed.place.map(|number| return (number * 2.0).round() as i32);
        };
        let first_simple = world.placed.len();
        let simple: HashMap<[i32; 3], u32> = world.far.iter().enumerate().map(|(at, placed)| return (key(placed), number(first_simple.saturating_add(at)))).collect();
        let thing = |placed: &Placed, kind: Kind| return thing_of(world, placed, kind);
        let itself = world.placed.iter().map(|placed| return thing(placed, Kind::Itself { simple: simple.get(&key(placed)).copied() }));
        let things: Vec<Thing> = itself.chain(world.far.iter().map(|placed| return thing(placed, Kind::Simple))).collect();
        let bodies = (0..number(world.models.len())).map(|model| return Body { pieces: vec![(model, None)], least: 0.0 }).collect();
        let from_afar: BTreeSet<u32> = world.far.iter().map(|placed| return placed.model).collect();
        let mut standing: BTreeMap<u32, Vec<[f32; 2]>> = BTreeMap::new();
        for thing in &things
        {
            standing.entry(thing.body).or_default().push([thing.placed.place[0], thing.placed.place[1]]);
        }
        let mut sets: BTreeMap<(&str, bool), Vec<u32>> = BTreeMap::new();
        for body in standing.keys()
        {
            if let Some(model) = usize::try_from(*body).ok().and_then(|body| return world.models.get(body))
            {
                sets.entry((&model.textures, from_afar.contains(body))).or_default().push(*body);
            }
        }
        let sets = sets
            .into_iter()
            .map(|((textures, is_lasting), bodies)| {
                let places: Vec<[f32; 2]> = bodies.iter().filter_map(|body| return standing.get(body)).flatten().copied().collect();
                let step = places.len().div_ceil(PLACES_OF_A_SET).max(1);
                return Set { bodies, textures: textures.to_string(), places: places.into_iter().step_by(step).collect(), is_lasting };
            })
            .collect();
        return Self { bodies, things, by_body: Vec::new(), sets, is_in_blocks: false, levels: None };
    }

    fn in_blocks(world: &World) -> Self
    {
        let mut blocks: BTreeMap<(&str, [i32; 2]), Vec<&Placed>> = BTreeMap::new();
        for placed in &world.placed
        {
            if let Some(model) = model_of(world, placed)
            {
                let [x, y, _] = placed.in_world(model.middle);
                // cast: allow a world is some kilometres wide
                let cell = [x, y].map(|side| return (side / BLOCK).floor() as i32);
                blocks.entry((&model.textures, cell)).or_default().push(placed);
            }
        }
        let mut plan = Self { bodies: Vec::new(), things: Vec::new(), by_body: Vec::new(), sets: Vec::new(), is_in_blocks: true, levels: None };
        let mut lasting: BTreeMap<&str, Set> = BTreeMap::new();
        for ((textures, _), pieces) in blocks
        {
            let (middle, reach) = ball_around(world, &pieces);
            let (body, block) = (number(plan.bodies.len()), number(plan.things.len()));
            let (simple_body, simple) = (body.saturating_add(1), block.saturating_add(1));
            let all = pieces.iter().map(|placed| return (placed.model, Some(**placed)));
            let is_large = |placed: &&&Placed| return model_of(world, placed).is_some_and(|model| return model.reach >= COARSE_REACH);
            let large = pieces.iter().filter(is_large).map(|placed| return (placed.model, Some(**placed)));
            plan.bodies.extend([Body { pieces: all.collect(), least: FINE }, Body { pieces: large.collect(), least: COARSE }]);
            let thing = |body: u32, kind: Kind| return Thing { body, placed: Placed::default(), middle, reach, kind, is_simple: false };
            plan.things.extend([thing(body, Kind::Block { simple }), thing(simple_body, Kind::SimpleBlock { block })]);
            let place = [middle[0], middle[1]];
            plan.sets.push(Set { bodies: vec![body], textures: textures.to_string(), places: vec![place], is_lasting: false });
            let set = lasting.entry(textures).or_insert_with(|| return Set { bodies: Vec::new(), textures: textures.to_string(), places: Vec::new(), is_lasting: true });
            set.bodies.push(simple_body);
            set.places.push(place);
        }
        plan.sets.extend(lasting.into_values());
        return plan;
    }
}

fn thing_of(world: &World, placed: &Placed, kind: Kind) -> Thing
{
    let model = model_of(world, placed);
    return Thing {
        body: placed.model,
        placed: *placed,
        middle: placed.in_world(model.map_or([0.0; 3], |model| return model.middle)),
        reach: placed.reaching(model.map_or(0.0, |model| return model.reach)),
        kind,
        is_simple: kind == Kind::Simple,
    };
}

/// The order in which places that lie near each other in both directions come after each
/// other: by the digits of both numbers in turn.
fn along_a_z(place: [f32; 2]) -> u64
{
    // cast: allow a world is some kilometres wide
    let [column, row] = place.map(|side| return ((side / NEIGHBOURS).floor() as i32).wrapping_add(1 << 15).cast_unsigned());
    return (0..16).zip((0..).step_by(2)).fold(0, |order, (digit, at)| {
        let [column, row] = [column, row].map(|number| return u64::from(number >> digit & 1));
        return order | (column | row << 1) << at;
    });
}

/// A ball that holds the balls around some things.
fn ball_around(world: &World, pieces: &[&Placed]) -> ([f32; 3], f32)
{
    let balls = || return pieces.iter().filter_map(|placed| return model_of(world, placed).map(|model| return (placed.in_world(model.middle), model.reach)));
    let mut least = [f32::MAX; 3];
    let mut most = [f32::MIN; 3];
    for (middle, reach) in balls()
    {
        for ((least, most), own) in least.iter_mut().zip(&mut most).zip(middle)
        {
            (*least, *most) = (least.min(own - reach), most.max(own + reach));
        }
    }
    let middle = [f32::midpoint(least[0], most[0]), f32::midpoint(least[1], most[1]), f32::midpoint(least[2], most[2])];
    let reach = balls().map(|(own, reach)| {
        let [x, y, z] = [own[0] - middle[0], own[1] - middle[1], own[2] - middle[2]];
        return (x * x + y * y + z * z).sqrt() + reach;
    });
    return (middle, reach.fold(0.0, f32::max));
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests
{
    use super::*;

    fn placed(model: u32, x: f32) -> Placed
    {
        return Placed { model, place: [x, 0.0, 0.0], ..Placed::default() };
    }

    #[test]
    fn a_thing_knows_the_simple_version_that_stands_at_its_place()
    {
        let model = |textures: &str| return Model { textures: textures.to_string(), reach: 5.0, ..Model::default() };
        let world = World { models: vec![model("city"), model("afar"), model("city")], placed: vec![placed(0, 10.0), placed(2, 90.0)], far: vec![placed(1, 10.0)], ..World::default() };
        let plan = Plan::of(&world);
        assert_eq!(plan.things.iter().map(|thing| return thing.kind).collect::<Vec<_>>(), [Kind::Itself { simple: Some(2) }, Kind::Itself { simple: None }, Kind::Simple]);
        assert_eq!(plan.sets.iter().map(|set| return (set.textures.as_str(), set.is_lasting, set.bodies.clone())).collect::<Vec<_>>(), [("afar", true, vec![1]), ("city", false, vec![0, 2])]);
    }

    #[test]
    fn what_stands_near_each_other_is_read_together_when_things_name_their_simple_versions()
    {
        let model = |textures: &str| return Model { textures: textures.to_string(), reach: 5.0, ..Model::default() };
        let linked = |model: u32, x: f32| return Placed { simple: Some(0), ..placed(model, x) };
        let models = vec![model("wall roof"), model("wall"), model("sheet"), model("lamp")];
        let lamps = (0..20_u8).map(|lamp| return placed(3, f32::from(lamp) * 90.0));
        let world = World { models, placed: [linked(0, 10.0), linked(1, 30.0)].into_iter().chain(lamps).collect(), far: vec![placed(2, 20.0)], ..World::default() };
        let plan = Plan::of(&world);
        let sets: Vec<(&str, bool, &[u32])> = plan.sets.iter().map(|set| return (set.textures.as_str(), set.is_lasting, set.bodies.as_slice())).collect();
        assert_eq!(sets, [("sheet", true, [2].as_slice()), ("roof wall", false, [0, 1].as_slice()), ("lamp", false, [3].as_slice())]);
        assert!(plan.levels.is_some() && plan.by_body.is_empty() && plan.things.len() == 23);
        assert!(along_a_z([0.0, 0.0]) < along_a_z([70.0, 0.0]) && along_a_z([70.0, 0.0]) < along_a_z([0.0, 70.0]));
    }

    #[test]
    fn without_simple_versions_the_pieces_of_a_block_are_drawn_as_one()
    {
        let model = |reach: f32| return Model { textures: "city".to_string(), reach, ..Model::default() };
        let world = World { models: vec![model(20.0), model(1.0), model(9.0)], placed: vec![placed(0, 10.0), placed(1, 40.0), placed(2, 500.0)], ..World::default() };
        let plan = Plan::of(&world);
        assert_eq!(plan.bodies.iter().map(|body| return body.pieces.iter().map(|(model, _)| return *model).collect::<Vec<_>>()).collect::<Vec<_>>(), [vec![0, 1], vec![0], vec![2], vec![2]], "the simple version of the first has no small thing");
        assert_eq!(plan.things.iter().map(|thing| return thing.kind).collect::<Vec<_>>(), [Kind::Block { simple: 1 }, Kind::SimpleBlock { block: 0 }, Kind::Block { simple: 3 }, Kind::SimpleBlock { block: 2 }]);
        assert!((plan.things[0].middle[0] - 15.5).abs() < 0.01 && plan.things[0].reach >= 25.4);
        assert_eq!(plan.sets.iter().filter(|set| return set.is_lasting).map(|set| return set.bodies.clone()).collect::<Vec<_>>(), [[1, 3]]);
        assert_eq!(plan.sets.len(), 3);
    }
}
