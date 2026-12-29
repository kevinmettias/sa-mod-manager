//! The shapes and textures that were read lately. A world is painted square by square,
//! and what stands in one mostly stands in the next one too.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use sa_mod_manager_world_scene::{Model, World};
use sa_mod_manager_world_view::{Look, Skin, Solid, Solids};

use super::world_files::WorldFiles;
use crate::prelude::AppError;

/// How much the shapes and the textures may take each before the ones that were not
/// used for the longest time are let go.
const MOST_BYTES: usize = 320 * 1024 * 1024;
/// How much of that is left then.
const LEFT_BYTES: usize = 220 * 1024 * 1024;

/// How many a module is asked for at once.
const SHAPES_AT_ONCE: usize = 48;
const TEXTURES_AT_ONCE: usize = 12;

/// The textures of one place, by their names.
type Skins = HashMap<String, Arc<Skin>>;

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
        let solid = |kept: &Option<Arc<Solid>>| return kept.as_ref().map_or(0, |solid| return solid.weight());
        make_room(&mut self.solids, solid);
        make_room(&mut self.skins, |skins| return skins.values().map(|skin| return skin.weight()).sum());
    }
}

/// Let go of what was not used for the longest time, when all of it weighs too much.
fn make_room<K: Clone + Eq + std::hash::Hash, T>(kept: &mut HashMap<K, Kept<T>>, weight: impl Fn(&T) -> usize)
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
        kept.retain(|_, kept| return kept.used > oldest);
    }
}

type Answer<T> = Result<Option<Vec<T>>, AppError>;

/// Gets shapes from the shelf, and what is not there from the package's module.
pub(super) struct Hands<'a>
{
    world: &'a World,
    shelf: &'a Mutex<Shelf>,
    files: &'a dyn WorldFiles,
    failure: Mutex<Option<AppError>>,
}

impl<'a> Hands<'a>
{
    pub(super) fn new(world: &'a World, shelf: &'a Mutex<Shelf>, files: &'a dyn WorldFiles) -> Self
    {
        return Self { world, shelf, files, failure: Mutex::new(None) };
    }

    /// Why something could not be read, if so.
    pub(super) fn failure(self) -> Option<AppError>
    {
        return self.failure.into_inner().unwrap_or_else(PoisonError::into_inner);
    }

    fn shelf(&self) -> std::sync::MutexGuard<'_, Shelf>
    {
        return self.shelf.lock().unwrap_or_else(PoisonError::into_inner);
    }

    fn model(&self, number: u32) -> Option<&'a Model>
    {
        return self.world.models.get(usize::try_from(number).ok()?);
    }

    /// Ask for these a few at a time.
    fn asked<T>(&self, names: &[&str], at_once: usize, read: impl Fn(&[&str]) -> Answer<T>) -> Vec<T>
    {
        let mut all = Vec::with_capacity(names.len());
        for some in names.chunks(at_once)
        {
            match read(some)
            {
                Ok(answer) => all.extend(answer.unwrap_or_default()),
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
        let places: BTreeSet<&str> = models.iter().map(|(_, model)| return model.textures.as_str()).filter(|place| return !place.is_empty()).collect();
        let mut there = HashMap::new();
        let mut missing = Vec::new();
        {
            let mut shelf = self.shelf();
            for place in places
            {
                match shelf.skins(place)
                {
                    Some(skins) => drop(there.insert(place, skins)),
                    None => missing.push(place),
                }
            }
        }
        for (place, textures) in missing.iter().zip(self.asked(&missing, TEXTURES_AT_ONCE, |some| return self.files.textures(some)))
        {
            let skins: Skins = textures.into_iter().map(|texture| return (texture.name.clone(), Arc::new(Skin::new(texture)))).collect();
            let skins = Arc::new(skins);
            let mut shelf = self.shelf();
            let used = shelf.clock;
            shelf.skins.insert((*place).to_string(), Kept { what: Arc::clone(&skins), used });
            there.insert(place, skins);
        }
        return there;
    }
}

impl Solids for Hands<'_>
{
    fn solids(&self, models: &[u32]) -> Vec<Option<Arc<Solid>>>
    {
        let mut solids: HashMap<u32, Option<Arc<Solid>>> = HashMap::new();
        {
            let mut shelf = self.shelf();
            solids.extend(models.iter().filter_map(|model| return Some((*model, shelf.solid(*model)?))));
        }
        let missing: Vec<(u32, &Model)> = models.iter().filter(|model| return !solids.contains_key(model)).filter_map(|model| return Some((*model, self.model(*model)?))).collect();
        if !missing.is_empty()
        {
            let names: Vec<&str> = missing.iter().map(|(_, model)| return model.shape.as_str()).collect();
            let shapes = self.asked(&names, SHAPES_AT_ONCE, |some| return self.files.shapes(some));
            let skins = self.skins_of(&missing);
            for ((number, model), shape) in missing.iter().zip(shapes)
            {
                let own = skins.get(model.textures.as_str());
                let looks = shape.surfaces.iter().map(|surface| return Look { skin: own.and_then(|own| return own.get(&surface.texture).cloned()), color: surface.color });
                let solid = Some(Arc::new(Solid::new(&shape, looks.collect())));
                let mut shelf = self.shelf();
                let used = shelf.clock;
                shelf.solids.insert(*number, Kept { what: solid.clone(), used });
                solids.insert(*number, solid);
            }
            self.shelf().make_room();
        }
        return models.iter().map(|model| return solids.get(model).cloned().flatten()).collect();
    }
}
