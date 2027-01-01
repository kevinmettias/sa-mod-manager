//! The shapes and textures that were read lately. A world is painted square by square,
//! and what stands in one mostly stands in the next one too.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use sa_mod_manager_world_scene::{Model, PackedTexture, World};
use sa_mod_manager_world_view::{Look, Skin, Solid, Solids};

use super::readers::Readers;
use super::world_files::WorldFiles;
use crate::prelude::AppError;

/// How much the shapes and the textures may take each before the ones that were not
/// used for the longest time are let go. All that is painted from at the same time in a
/// dense city takes about this much.
const MOST_BYTES: usize = 480 * 1024 * 1024;
/// How much of that is left then.
const LEFT_BYTES: usize = 400 * 1024 * 1024;

/// A triangle that is smaller than this many times what the smallest thing reaches from its
/// middle is not made out either.
const SMALLEST: f32 = 1.4;

/// The picture of the whole world shows a metre as one point. No texture has to be larger for
/// that along a side: the largest ones lie over a whole district and have a few pixels for a
/// metre then, and all others have more.
const LONGEST_FROM_AFAR: u32 = 256;

/// A world, and which of its models have their textures in the same set. What is in one set
/// mostly stands together and is read out of the same file.
pub(super) struct SortedWorld
{
    pub(super) world: Arc<World>,
    /// Models with the same textures lie in the same file. Where each texture has a place of its
    /// own instead, the same few are worn from one end of the world to the other.
    is_in_sets: bool,
    together: HashMap<String, Vec<u32>>,
    /// Different models can share just a few of the same textures.
    textures: Readers,
}

impl SortedWorld
{
    pub(super) fn of(world: Arc<World>, is_in_sets: bool) -> Self
    {
        let mut together: HashMap<String, Vec<u32>> = HashMap::new();
        if !is_in_sets
        {
            return Self { world, is_in_sets, together, textures: Readers::default() };
        }
        let seen: BTreeSet<u32> = world.placed.iter().chain(&world.far).map(|placed| return placed.model).collect();
        for (number, model) in (0..).zip(&world.models).filter(|(number, _)| return seen.contains(number))
        {
            match together.get_mut(&model.textures)
            {
                Some(models) => models.push(number),
                None => drop(together.insert(model.textures.clone(), vec![number])),
            }
        }
        return Self { world, is_in_sets, together, textures: Readers::default() };
    }

    /// What nobody else has to read while one reads this model: the file it is in, by the
    /// textures in there, or else the model alone.
    fn read_as<'m>(&self, model: &'m Model) -> &'m str
    {
        return if self.is_in_sets { &model.textures } else { &model.shape };
    }
}

/// What is going to be painted, which says what is worth reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wanted
{
    /// All of it, piece by piece. What stands beside a piece is needed for the next one.
    AllOfTheWorld,
    OnePlace,
}

/// The textures of one place, by their names.
type Skins = HashMap<String, Arc<Skin>>;

fn skins_from(textures: Vec<PackedTexture>) -> Skins
{
    return textures.into_iter().map(|texture| return (texture.name.clone(), Arc::new(Skin::new(texture)))).collect();
}

/// The places where a model has its textures, the one that is looked at first in front.
fn places_of(model: &Model) -> impl Iterator<Item = &str>
{
    return model.textures.split(' ').filter(|place| return !place.is_empty());
}

struct Kept<T>
{
    what: T,
    used: u64,
}

#[derive(Default)]
pub(super) struct Shelf
{
    solids: HashMap<u32, Kept<Option<Arc<Solid>>>>,
    skins: HashMap<String, Kept<Arc<Skins>>>,
    clock: u64,
}

impl Shelf
{
    fn solid(&mut self, model: u32) -> Option<Option<Arc<Solid>>>
    {
        self.clock = self.clock.saturating_add(1);
        let kept = self.solids.get_mut(&model)?;
        kept.used = self.clock;
        return Some(kept.what.clone());
    }

    fn skins(&mut self, place: &str) -> Option<Arc<Skins>>
    {
        self.clock = self.clock.saturating_add(1);
        let kept = self.skins.get_mut(place)?;
        kept.used = self.clock;
        return Some(Arc::clone(&kept.what));
    }

    fn make_room(&mut self)
    {
        // A texture is there as long as one of its solids is, so each of them bears a part of it.
        let solid = |kept: &Option<Arc<Solid>>| {
            return kept.as_ref().map_or(0, |solid| {
                let parts = solid.skins().map(|skin| return skin.weight().checked_div(Arc::strong_count(skin)).unwrap_or_default());
                return parts.fold(solid.weight(), usize::saturating_add);
            });
        };
        let is_used = |kept: &Option<Arc<Solid>>| return kept.as_ref().is_some_and(|solid| return Arc::strong_count(solid) > 1);
        make_room(&mut self.solids, solid, is_used);
        // The textures themselves stay as long as a solid has them.
        make_room(&mut self.skins, |skins| return skins.values().map(|skin| return skin.weight()).sum(), |_| return false);
    }
}

/// Let go of what was not used for the longest time, when all of it weighs too much. What
/// somebody paints with right now is kept: letting go of it would free nothing, and the next
/// one would read it again.
fn make_room<K: Eq + std::hash::Hash, T>(kept: &mut HashMap<K, Kept<T>>, weight: impl Fn(&T) -> usize, is_used: impl Fn(&T) -> bool)
{
    let mut weights: Vec<(u64, usize)> = kept.values().map(|kept| return (kept.used, weight(&kept.what))).collect();
    let all = weights.iter().fold(0_usize, |sum, (_, weight)| return sum.saturating_add(*weight));
    if all <= MOST_BYTES
    {
        return;
    }
    weights.sort_unstable_by_key(|(used, _)| return std::cmp::Reverse(*used));
    let mut sum = 0_usize;
    let oldest = weights.iter().find(|(_, weight)| {
        sum = sum.saturating_add(*weight);
        return sum > LEFT_BYTES;
    });
    if let Some((oldest, _)) = oldest.copied()
    {
        kept.retain(|_, kept| return kept.used > oldest || is_used(&kept.what));
    }
}

type Answer<T> = Result<Option<Vec<T>>, AppError>;

/// Gets shapes from the shelf, and what is not there from the package's module.
pub(super) struct Hands<'a>
{
    world: &'a SortedWorld,
    wanted: Wanted,
    shelf: &'a Mutex<Shelf>,
    readers: &'a Readers,
    files: &'a dyn WorldFiles,
    failure: Mutex<Option<AppError>>,
}

impl<'a> Hands<'a>
{
    pub(super) fn new((world, wanted): (&'a SortedWorld, Wanted), (shelf, readers): (&'a Mutex<Shelf>, &'a Readers), files: &'a dyn WorldFiles) -> Self
    {
        return Self { world, wanted, shelf, readers, files, failure: Mutex::new(None) };
    }

    /// Why something could not be read, if so.
    pub(super) fn failure(self) -> Option<AppError>
    {
        return self.failure.into_inner().unwrap_or_else(PoisonError::into_inner);
    }

    /// Add those of the models that are on the shelf and not there yet.
    fn take_from_shelf(&self, models: &[u32], solids: &mut HashMap<u32, Option<Arc<Solid>>>)
    {
        let mut shelf = self.shelf();
        for model in models
        {
            if let Entry::Vacant(place) = solids.entry(*model)
                && let Some(solid) = shelf.solid(*model)
            {
                place.insert(solid);
            }
        }
    }

    /// These models with all others of their sets that can be seen and are not on the shelf:
    /// opening the file of a set takes as long as reading a good part of it.
    fn all_of_the_sets(&self, models: &[(u32, &'a Model)], least: f32) -> Vec<(u32, &'a Model)>
    {
        let sets: BTreeSet<&str> = models.iter().map(|(_, model)| return model.textures.as_str()).collect();
        let asked: BTreeSet<u32> = models.iter().map(|(number, _)| return *number).collect();
        let shelf = self.shelf();
        let all = sets.iter().filter_map(|set| return self.world.together.get(*set)).flatten();
        let all = all.filter_map(|number| return Some((*number, self.model(*number)?)));
        return all.filter(|(number, model)| return asked.contains(number) || (model.reach >= least && !shelf.solids.contains_key(number))).collect();
    }

    fn has_failed(&self) -> bool
    {
        return self.failure.lock().unwrap_or_else(PoisonError::into_inner).is_some();
    }

    fn shelf(&self) -> std::sync::MutexGuard<'_, Shelf>
    {
        return self.shelf.lock().unwrap_or_else(PoisonError::into_inner);
    }

    fn model(&self, number: u32) -> Option<&'a Model>
    {
        return self.world.world.models.get(usize::try_from(number).ok()?);
    }

    /// Ask for these until all are there: a module gives as many at once as it can.
    fn asked<T>(&self, names: &[&str], read: impl Fn(&[&str]) -> Answer<T>) -> Vec<T>
    {
        let mut all: Vec<T> = Vec::with_capacity(names.len());
        while let Some(left) = names.get(all.len()..).filter(|left| return !left.is_empty())
        {
            match read(left)
            {
                Ok(Some(answer)) if !answer.is_empty() => all.extend(answer),
                Ok(_) => break,
                Err(reason) =>
                {
                    *self.failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(reason);
                    break;
                }
            }
        }
        return all;
    }

    /// Put the textures of these models on the shelf that are not there yet, and give all.
    fn skins_of(&self, models: &[(u32, &'a Model)]) -> HashMap<&'a str, Arc<Skins>>
    {
        let mut places: BTreeSet<&str> = models.iter().flat_map(|(_, model)| return places_of(model)).collect();
        let mut there = HashMap::new();
        while !places.is_empty() && !self.has_failed()
        {
            // Claim individual names, separately from the groups of models.
            // Publish our own reads before waiting for the rest on another tile.
            let Some(turn) = self.world.textures.take_on(&places) else
            {
                continue;
            };
            let mut missing = Vec::new();
            {
                let mut shelf = self.shelf();
                places.retain(|&place| {
                    if let Some(skins) = shelf.skins(place)
                    {
                        there.insert(place, skins);
                        return false;
                    }
                    if turn.has(place)
                    {
                        missing.push(place);
                        return false;
                    }
                    return true;
                });
            }
            if !missing.is_empty()
            {
                let found = self.read_skins(&missing);
                let mut shelf = self.shelf();
                let used = shelf.clock;
                for (place, skins) in found
                {
                    shelf.skins.insert(place.to_string(), Kept { what: Arc::clone(&skins), used });
                    there.insert(place, skins);
                }
            }
        }
        return there;
    }

    fn read_skins(&self, missing: &[&'a str]) -> Vec<(&'a str, Arc<Skins>)>
    {
        // A new neighbourhood can need hundreds of texture dictionaries.
        // Split the long reads while keeping each partial answer with its own names.
        let read = |places: &[&'a str]| {
            let longest = (self.wanted == Wanted::AllOfTheWorld).then_some(LONGEST_FROM_AFAR);
            let sets = self.asked(places, |some| return self.files.textures(some, longest));
            return places.iter().copied().zip(sets).map(|(name, set)| return (name, Arc::new(skins_from(set)))).collect::<Vec<_>>();
        };
        let mut turns = Vec::new();
        if self.wanted == Wanted::OnePlace
        {
            for _ in 1..missing.len().div_ceil(24).min(4)
            {
                let Some(turn) = self.readers.spare() else
                {
                    break;
                };
                turns.push(turn);
            }
        }
        if turns.is_empty()
        {
            return read(missing);
        }
        return std::thread::scope(|scope| {
            let mut parts = missing.chunks(missing.len().div_ceil(turns.len().saturating_add(1)));
            let first = parts.next().unwrap_or_default();
            let others: Vec<_> = parts.zip(turns).map(|(part, turn)| return scope.spawn(move || {
                let _turn = turn;
                return read(part);
            })).collect();
            let mut found = read(first);
            found.extend(others.into_iter().flat_map(sa_mod_manager_foundation::at_once::answer_of));
            return found;
        });
    }
}

impl Solids for Hands<'_>
{
    fn solids(&self, models: &[u32], least: f32) -> Vec<Option<Arc<Solid>>>
    {
        let mut solids: HashMap<u32, Option<Arc<Solid>>> = HashMap::new();
        // What is painted from close by later on needs every triangle, and the shelf is empty then.
        let smallest = if self.wanted == Wanted::AllOfTheWorld { least * SMALLEST } else { 0.0 };
        loop
        {
            self.take_from_shelf(models, &mut solids);
            let missing = models.iter().filter(|model| return !solids.contains_key(model)).filter_map(|model| return Some((*model, self.model(*model)?)));
            let mut missing: Vec<(u32, &Model)> = missing.collect();
            if missing.is_empty() || self.has_failed()
            {
                break;
            }
            // Those that another square is reading are there a moment later.
            let Some(turn) = self.readers.take_on(&missing.iter().map(|(_, model)| return self.world.read_as(model)).collect()) else
            {
                continue;
            };
            // Somebody may have been through with them just before this turn began.
            self.take_from_shelf(models, &mut solids);
            missing.retain(|(number, model)| return turn.has(self.world.read_as(model)) && !solids.contains_key(number));
            if self.wanted == Wanted::AllOfTheWorld && !missing.is_empty() && self.world.is_in_sets
            {
                missing = self.all_of_the_sets(&missing, least);
            }
            // Those that lie in the same file come after each other, so it is opened once.
            missing.sort_by_key(|(_, model)| return model.shape.as_str());
            let names: Vec<&str> = missing.iter().map(|(_, model)| return model.shape.as_str()).collect();
            let shapes = self.asked(&names, |some| return self.files.shapes(some, smallest));
            let skins = self.skins_of(&missing);
            for ((number, model), shape) in missing.iter().zip(shapes)
            {
                let mut shape = shape;
                let own = skins_from(std::mem::take(&mut shape.textures));
                let skin = |name: &String| return own.get(name).or_else(|| return places_of(model).find_map(|place| return skins.get(place)?.get(name)));
                let looks = shape.surfaces.iter().map(|surface| return Look::new(surface, skin(&surface.texture)));
                let solid = Some(Arc::new(Solid::new(&shape, looks.collect())));
                let mut shelf = self.shelf();
                let used = shelf.clock;
                shelf.solids.insert(*number, Kept { what: solid.clone(), used });
                solids.insert(*number, solid);
            }
            // One that no answer came for is not asked for again.
            for (number, _) in &missing
            {
                solids.entry(*number).or_default();
            }
            self.shelf().make_room();
        }
        return models.iter().map(|model| return solids.get(model).cloned().flatten()).collect();
    }
}
