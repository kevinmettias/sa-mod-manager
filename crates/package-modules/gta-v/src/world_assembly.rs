//! The world of GTA V put together from the surveys of its archives: a thing in one archive
//! can have its model in another one and wear the textures of a third.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Bound;

use sa_mod_manager_gta_v_codec::{Level, MapFile, MapThing, ModelAt, Survey, TextureAt, ThingKind, part_textures};
use sa_mod_manager_world_scene::{Model, Placed, World};

use crate::asked_for_maps::standing;
use crate::water::{Channels, surfaces};

/// Things without a simple version are seen from afar as well when the game itself shows them
/// from this far away, in metres, and they reach this far from their middle: trees, bridges,
/// cranes. All else is lost in the picture of the whole state.
const SEEN_FROM: f32 = 150.0;
const LEAST_REACH: f32 = 3.0;
/// The bit of noon in the hours at which something is there.
const NOON: u32 = 1 << 12;
/// The round in which water is drawn. It has no picture.
const WATER: u8 = 6;

/// A texture by its name: the archive it lies in, and where.
type Textures<'a> = BTreeMap<&'a str, (&'a str, &'a TextureAt)>;

/// Of all textures of one name the one with the most pixels, and the first one among equals.
fn textures_of<'a>(surveys: &'a [(&'a str, Survey)]) -> Textures<'a>
{
    let mut textures = Textures::new();
    for (archive, survey) in surveys
    {
        for texture in &survey.textures
        {
            if textures.get(texture.name.as_str()).is_none_or(|(_, other)| return texture.pixels > other.pixels)
            {
                textures.insert(&texture.name, (archive, texture));
            }
        }
    }
    return textures;
}

/// Mirror-only copies of trees and window lighting can extend through the opaque models,
/// especially around canals, and a reflection proxy is a helper mesh kilometres wide.
fn is_visible(name: &str) -> bool
{
    return !name.contains("reflprox") && !name.contains("mirroronly") && !name.contains("mirror_only");
}

/// Of all models of one name the one with the most corners.
fn models_of<'a>(surveys: &'a [(&'a str, Survey)], needed: &BTreeSet<u32>) -> HashMap<u32, (&'a str, &'a ModelAt)>
{
    let mut models: HashMap<u32, (&str, &ModelAt)> = HashMap::new();
    for (archive, survey) in surveys
    {
        for model in survey.models.iter().filter(|model| return model.corners > 0 && needed.contains(&model.model) && is_visible(&model.name))
        {
            if models.get(&model.model).is_none_or(|(_, other)| return model.corners > other.corners)
            {
                models.insert(model.model, (archive, model));
            }
        }
    }
    return models;
}

/// The textures by the words of their names.
fn by_words<'a>(textures: &Textures<'a>) -> HashMap<&'a str, Vec<&'a str>>
{
    let mut by_word: HashMap<&str, Vec<&str>> = HashMap::new();
    for name in textures.keys()
    {
        for word in name.split('_').filter(|word| return !word.is_empty())
        {
            by_word.entry(word).or_default().push(name);
        }
    }
    return by_word;
}

/// The chooser considers district prefixes, explicit references, and names sharing
/// at least two words. Preserve lexical order for ties without scanning every texture.
fn candidates<'a>(model: &ModelAt, textures: &Textures<'a>, by_word: &HashMap<&str, Vec<&'a str>>) -> Vec<&'a str>
{
    let district = model.name.split('_').take(2).collect::<Vec<_>>().join("_");
    let mut names: BTreeSet<&str> = textures.range::<str, _>((Bound::Included(district.as_str()), Bound::Unbounded)).map(|(name, _)| return *name).take_while(|name| return name.starts_with(&district)).collect();
    let references = model.parts.iter().flat_map(|part| return part.diffuse.iter().chain(&part.textures));
    names.extend(references.filter_map(|reference| return textures.get_key_value(reference.as_str())).map(|(name, _)| return *name));
    let mut seen = BTreeSet::new();
    for name in model.name.split('_').filter_map(|word| return by_word.get(word)).flatten()
    {
        if !seen.insert(*name)
        {
            names.insert(name);
        }
    }
    return names.into_iter().collect();
}

fn looks<'a>(model: &ModelAt, textures: &Textures<'a>, by_word: &HashMap<&str, Vec<&'a str>>) -> Vec<Option<&'a str>>
{
    // A fully bound material needs no search over a district. Keep the
    // heuristic only for models with a part whose shader has no diffuse sampler.
    if model.parts.iter().any(|part| return part.diffuse.is_none() && part.round != WATER)
    {
        return part_textures(&model.name, &model.parts, &candidates(model, textures, by_word));
    }
    let own = |diffuse: &Option<String>| return textures.get_key_value(diffuse.as_deref()?).map(|(name, _)| return *name);
    return model.parts.iter().map(|part| return if part.round == WATER { None } else { own(&part.diffuse) }).collect();
}

/// A model as the world has it. `world::parse_shape` and `world::parse_texture` read the
/// places again.
fn as_told(archive: &str, model: &ModelAt, textures: &Textures<'_>, by_word: &HashMap<&str, Vec<&str>>) -> Model
{
    let place = |name: &str| return textures.get(name).map(|(archive, texture)| return format!("{archive}:{}:{}", texture.block, texture.name));
    let looks = looks(model, textures, by_word);
    let names: Vec<&str> = looks.iter().map(|look| return look.unwrap_or_default()).collect();
    let mut shape = format!("{archive}:{}:{}:{}", model.block, model.inner, names.join(","));
    for mask in model.masks.iter().filter_map(|mask| return place(mask))
    {
        shape.push('|');
        shape.push_str(&mask);
    }
    let mut places: Vec<String> = Vec::new();
    for texture in looks.iter().flatten().filter_map(|look| return place(look))
    {
        if !places.contains(&texture)
        {
            places.push(texture);
        }
    }
    return Model { shape, textures: places.join(" "), middle: model.middle, reach: model.reach };
}

/// Where a thing is: the number of its map file, and its own in there.
type At = (usize, usize);

/// The map files of what stands there in ordinary play, each name once. The game has other
/// lists with the name of a map file, and the one with the most things is that file.
struct Maps<'a>
{
    files: Vec<&'a MapFile>,
    by_name: HashMap<u32, usize>,
}

impl<'a> Maps<'a>
{
    fn of(surveys: &'a [(&'a str, Survey)]) -> Self
    {
        let mut maps = Self { files: Vec::new(), by_name: HashMap::new() };
        for file in standing(surveys.iter().flat_map(|(_, survey)| return &survey.maps).collect())
        {
            let known = maps.by_name.get(&file.name).copied();
            match known.and_then(|known| return maps.files.get_mut(known))
            {
                Some(known) if known.things.len() < file.things.len() => *known = file,
                Some(_) => {}
                None =>
                {
                    maps.by_name.insert(file.name, maps.files.len());
                    maps.files.push(file);
                }
            }
        }
        return maps;
    }

    fn thing(&self, (file, place): At) -> Option<&'a MapThing>
    {
        return self.files.get(file)?.things.get(place);
    }

    /// The simple version of a thing: in its own file when that has a simpler one under this
    /// number, and else in the parent file.
    fn simple(&self, (file, place): At) -> Option<At>
    {
        let own = self.thing((file, place))?;
        let number = usize::try_from(own.parent?).ok()?;
        let above = self.files.get(file).and_then(|file| return self.by_name.get(&file.parent)).copied();
        return [Some(file), above].into_iter().flatten().map(|file| return (file, number)).find(|at| {
            return self.thing(*at).is_some_and(|other| return other.level.simplicity() > own.level.simplicity());
        });
    }

    fn all(&self) -> impl Iterator<Item = (At, &'a MapThing)>
    {
        return self.files.iter().enumerate().flat_map(|(number, file)| return file.things.iter().enumerate().map(move |(place, thing)| return ((number, place), thing)));
    }
}

/// Everything that stands in the world by day, with the simple versions that the game has for
/// it, each thing naming its own.
pub(crate) fn put_together(surveys: &[(&str, Survey)]) -> World
{
    let maps = Maps::of(surveys);
    let needed: BTreeSet<u32> = maps.all().map(|(_, thing)| return thing.model).collect();
    let (textures, models) = (textures_of(surveys), models_of(surveys, &needed));
    let by_word = by_words(&textures);
    let kinds: HashMap<u32, &ThingKind> = surveys.iter().flat_map(|(_, survey)| return &survey.kinds).map(|kind| return (kind.model, kind)).collect();
    let is_there_by_day = |model: u32| return kinds.get(&model).and_then(|kind| return kind.hours).is_none_or(|hours| return hours & NOON != 0);

    let mut world = World::default();
    let mut channels = Channels::default();
    let mut numbers: HashMap<u32, Option<u32>> = HashMap::new();
    let mut number_of = |model: u32, world: &mut World| {
        return *numbers.entry(model).or_insert_with(|| {
            let (archive, found) = models.get(&model).filter(|_| return is_there_by_day(model))?;
            let number = u32::try_from(world.models.len()).ok()?;
            world.models.push(as_told(archive, found, &textures, &by_word));
            channels.record(number, &found.water);
            return Some(number);
        });
    };
    let placed = |model: u32, thing: &MapThing| return Placed { model, place: thing.place, turn: thing.turn, scale: thing.scale, simple: None, gives_way: thing.gives_way };

    // The simple versions first: the others name them by their numbers.
    let mut far: HashMap<At, u32> = HashMap::new();
    let mut places: Vec<At> = Vec::new();
    for (at, thing) in maps.all().filter(|(_, thing)| return matches!(thing.level, Level::Simple(_)))
    {
        if let Some(model) = number_of(thing.model, &mut world)
        {
            far.insert(at, u32::try_from(places.len()).unwrap_or(u32::MAX));
            places.push(at);
            world.far.push(placed(model, thing));
        }
    }
    // One whose model is not there is passed over, and the next simpler one stands for it.
    let simple = |at: At| return std::iter::successors(maps.simple(at), |at| return maps.simple(*at)).find_map(|at| return far.get(&at).copied());
    for (own, at) in world.far.iter_mut().zip(&places)
    {
        own.simple = simple(*at);
    }
    let mut lasting = Vec::new();
    for (at, thing) in maps.all().filter(|(_, thing)| return !matches!(thing.level, Level::Simple(_)))
    {
        let Some(model) = number_of(thing.model, &mut world) else
        {
            continue;
        };
        let own = Placed { simple: simple(at), gives_way: 0.0, ..placed(model, thing) };
        let seen_from = thing.seen_from.or_else(|| return kinds.get(&thing.model).map(|kind| return kind.seen_from)).unwrap_or_default();
        let reach = models.get(&thing.model).map_or(0.0, |(_, model)| return own.reaching(model.reach));
        let is_seen_from_afar = own.simple.is_none() && seen_from >= SEEN_FROM && reach >= LEAST_REACH;
        if is_seen_from_afar { lasting.push(own) } else { world.placed.push(own) }
    }
    world.near_only = u32::try_from(world.placed.len()).unwrap_or(u32::MAX);
    world.placed.extend(lasting);

    world.water = surfaces();
    let initial = world.water.len();
    for placed in &world.placed
    {
        channels.place(*placed, initial, &mut world.water);
    }
    return world;
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use sa_mod_manager_gta_v_codec::PartLook;

    fn model(model: u32, name: &str, diffuse: Option<&str>) -> ModelAt
    {
        let look = PartLook { diffuse: diffuse.map(str::to_string), textures: Vec::new(), round: 0 };
        return ModelAt { model, name: name.to_string(), block: u64::from(model) * 512, corners: 3, reach: 5.0, parts: vec![look], ..ModelAt::default() };
    }

    fn thing(model: u32, level: Level, x: f32, parent: Option<u32>) -> MapThing
    {
        return MapThing { model, place: [x, 0.0, 50.0], turn: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 2], level, parent, seen_from: None, gives_way: if level.simplicity() > 0 { 100.0 } else { 0.0 } };
    }

    fn texture(name: &str, block: u64, pixels: u32) -> TextureAt
    {
        return TextureAt { name: name.to_string(), block, pixels };
    }

    /// Two houses with one simple version, which has a simpler one in the same file, and a
    /// tree without any. The houses' models lie in the other archive.
    fn street() -> Vec<(&'static str, Survey)>
    {
        let houses = MapFile { name: 1, parent: 2, is_asked_for: false, things: vec![thing(10, Level::Itself, 0.0, Some(1)), thing(11, Level::Itself, 30.0, Some(1)), thing(12, Level::Alone, 60.0, None)] };
        let simple = MapFile { name: 2, parent: 0, is_asked_for: false, things: vec![thing(21, Level::Simple(2), 20.0, None), thing(20, Level::Simple(1), 15.0, Some(0))] };
        let other = MapFile { name: 2, parent: 0, is_asked_for: false, things: Vec::new() };
        let kinds = vec![ThingKind { model: 12, seen_from: 200.0, hours: None }];
        let first = Survey { maps: vec![houses, other], kinds, textures: vec![texture("wall", 1, 16)], ..Survey::default() };
        let models = vec![model(10, "a_1_house", Some("wall")), model(11, "a_1_shop", Some("own")), model(12, "tree", None), model(20, "a_1_slod1_children", Some("sheet")), model(21, "a_1_slod2_children", Some("sheet"))];
        let second = Survey { maps: vec![simple], models, textures: vec![texture("wall", 2, 64), texture("sheet", 3, 64), texture("tree", 4, 64)], ..Survey::default() };
        return vec![("x.rpf", first), ("y.rpf", second)];
    }

    #[test]
    fn each_thing_names_the_simple_version_that_stands_for_it()
    {
        let world = put_together(&street());
        let places = |placed: &[Placed]| return placed.iter().map(|placed| return (placed.place[0], placed.simple, placed.gives_way)).collect::<Vec<_>>();
        assert_eq!(places(&world.far), [(20.0, None, 100.0), (15.0, Some(0), 100.0)]);
        assert_eq!(places(&world.placed), [(0.0, Some(1), 0.0), (30.0, Some(1), 0.0), (60.0, None, 0.0)]);
        assert_eq!(world.near_only, 2, "the tree is seen from afar");
        assert_eq!(World::from_bytes(&world.to_bytes()).as_ref(), Ok(&world));
    }

    #[test]
    fn a_simple_version_without_a_model_is_passed_over()
    {
        let mut surveys = street();
        surveys[1].1.models.retain(|model| return model.model != 20);
        let world = put_together(&surveys);
        assert_eq!((world.far.len(), world.placed[0].simple, world.placed[1].simple), (1, Some(0), Some(0)));
        surveys[1].1.models.retain(|model| return model.model != 21);
        let world = put_together(&surveys);
        assert!(world.far.is_empty() && !world.is_linked() && world.placed.len() == 3);
    }

    #[test]
    fn a_model_wears_the_largest_sheet_of_the_name_wherever_it_lies()
    {
        let world = put_together(&street());
        let told = |number: usize| return world.placed.get(number).and_then(|placed| return world.models.get(placed.model as usize)).expect("it is there");
        assert_eq!((told(0).shape.as_str(), told(0).textures.as_str()), ("y.rpf:5120:0:wall", "y.rpf:2:wall"));
        assert_eq!((told(1).shape.as_str(), told(1).textures.as_str()), ("y.rpf:5632:0:", ""), "it brings that sheet itself");
        assert_eq!(told(2).textures, "y.rpf:4:tree", "its material names none");
    }

    #[test]
    fn what_is_there_only_at_night_or_only_in_mirrors_is_left_out()
    {
        let mut surveys = street();
        surveys[0].1.kinds = vec![ThingKind { model: 10, seen_from: 50.0, hours: Some(0x01e0_007f) }, ThingKind { model: 11, seen_from: 50.0, hours: Some(0x00ff_ffff) }];
        surveys[1].1.models[2].name = "tree_reflproxy".to_string();
        assert_eq!(put_together(&surveys).placed.iter().map(|placed| return placed.place[0]).collect::<Vec<_>>(), [30.0]);
    }

    #[test]
    fn indexed_candidates_match_the_full_texture_search()
    {
        let names = ["hw1_01_ground_lod", "hw1_01_superlod", "cs_forest_01_lod", "prop_bbq", "other", "map_b"];
        let survey = Survey { textures: names.iter().map(|name| return texture(name, 0, 16)).collect(), ..Survey::default() };
        let surveys = [("x.rpf", survey)];
        let textures = textures_of(&surveys);
        let all: Vec<_> = textures.keys().copied().collect();
        for name in ["hw1_01_ground", "zz_forest_01", "prop_bbq", "unknown"]
        {
            let mut model = model(1, name, None);
            model.parts[0].textures = vec!["map_b".to_string()];
            let subset = candidates(&model, &textures, &by_words(&textures));
            assert!(subset.contains(&"map_b"));
            assert_eq!(part_textures(name, &model.parts, &subset), part_textures(name, &model.parts, &all));
        }
    }
}
