//! The city as it stands, for the view from above: every thing in its place, its shape and
//! its textures. The formats are in `docs/formats/gta-iv-world.md`.
//!
//! `common/data/gta.dat` names the lists of models (`.ide`) and of what stands where
//! (`.wpl`), `common/data/images.txt` the archives with the models, their textures and most
//! lists of what stands where.

mod drawable;
pub(super) mod lists;
mod placements;
mod rooms;
mod resource_data;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::indexing_slicing)]
mod tests;
mod textures;
mod water;

use std::collections::HashMap;

use sa_mod_manager_world_scene::{Model, PackedTexture, Placed, Shape, World};

use super::cipher;
use crate::archive_cipher::ArchiveCipher;
use crate::image_archive::{EntryRange, ImageArchive};
use crate::{CodecError, FileSource};

use lists::{Lists, Models};
use placements::Standing;
pub(super) use rooms::{Room, StandingThing, Surroundings, surroundings, surroundings_files};
use resource_data::ResourceData;

const MODEL: &str = "wdr";
const MODELS: &str = "wdd";
const TEXTURES: &str = "wtd";
const PLACEMENTS: &str = "wpl";

/// As much is handed over at once.
const MOST_BYTES: usize = 16 * 1024 * 1024;

/// Things without a simple version are seen from afar as well when the game itself shows
/// them from this far away, in metres, and they reach this far from their middle: trees,
/// bridges, cranes. All else is lost in the picture of the whole city.
const SEEN_FROM: f32 = 150.0;
const LEAST_REACH: f32 = 3.0;

/// The files the city is made of, as far as the game's folder has them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldFiles
{
    /// Small ones, which say what there is and where.
    pub lists: Vec<String>,
    pub archives: Vec<String>,
}

/// Which files the city is made of.
///
/// # Errors
///
/// When the game's list of lists is missing.
pub fn world_files<S: FileSource>(source: &S) -> Result<WorldFiles, CodecError>
{
    let lists = Lists::find(source)?;
    return Ok(WorldFiles { archives: lists.archives.clone(), lists: lists.all_but_archives() });
}

/// Where a file lies: the archive, and its place in there.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FilePlace
{
    archive: String,
    range: EntryRange,
    /// Which one of the models in the file is meant, by the hash of its name.
    model: Option<u32>,
}

impl FilePlace
{
    fn to_text(&self) -> String
    {
        let EntryRange { offset, length } = self.range;
        let model = self.model.map_or_else(String::new, |model| return format!(":{model}"));
        return format!("{}:{offset}:{length}{model}", self.archive);
    }

    fn from_text(text: &str) -> Result<Self, CodecError>
    {
        let read = || {
            let mut parts = text.split(':');
            let (archive, offset, length) = (parts.next()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
            let model = parts.next().map(str::parse).transpose().ok()?;
            return Some(Self { archive: archive.to_string(), range: EntryRange { offset, length }, model });
        };
        return read().ok_or_else(|| return CodecError::new(format!("`{text}` is no place of a file")));
    }

    fn is_in_the_same_file(&self, other: &Self) -> bool
    {
        return self.archive == other.archive && self.range == other.range;
    }
}

/// The files of all archives that the city is made of, by their names.
struct Archived
{
    files: HashMap<String, FilePlace>,
}

impl Archived
{
    fn open<S: FileSource>(source: &S, archives: &[String], key: &dyn Fn() -> Result<ArchiveCipher, CodecError>) -> Result<Self, CodecError>
    {
        let mut opened: Option<ArchiveCipher> = None;
        let mut files = HashMap::new();
        for path in archives
        {
            let archive = ImageArchive::open(source, path, || {
                if opened.is_none()
                {
                    opened = Some(key()?);
                }
                return opened.as_ref().ok_or_else(|| return CodecError::new("no key"));
            })?;
            let is_needed = |name: &str| return name.rsplit_once('.').is_some_and(|(_, ending)| return [MODEL, MODELS, TEXTURES, PLACEMENTS].contains(&ending));
            for (name, range) in archive.entries().filter(|(name, _)| return is_needed(name))
            {
                files.insert(name.to_string(), FilePlace { archive: path.clone(), range, model: None });
            }
        }
        return Ok(Self { files });
    }

    fn find(&self, stem: &str, ending: &str) -> Option<&FilePlace>
    {
        return self.files.get(&format!("{stem}.{ending}"));
    }
}

/// Everything that stands in the city by day, and its water.
///
/// # Errors
///
/// When the lists or an archive cannot be read, or nothing stands anywhere.
pub fn city_world<S: FileSource>(source: &S) -> Result<World, CodecError>
{
    return world_with(source, &|| return cipher(source));
}

fn world_with<S: FileSource>(source: &S, key: &dyn Fn() -> Result<ArchiveCipher, CodecError>) -> Result<World, CodecError>
{
    let lists = Lists::find(source)?;
    let archived = Archived::open(source, &lists.archives, key)?;
    let models = Models::read(source, &lists.models)?;
    let standing = Standing::read(source, &lists.placements, &archived)?;
    let mut city = City { models: &models, archived: &archived, numbers: HashMap::new(), world: World::default() };
    let (mut near_only, mut lasting) = (Vec::new(), Vec::new());
    for (thing, has_a_simple_version) in &standing.near
    {
        let Some((placed, seen_from, reach)) = city.placed(thing) else
        {
            continue;
        };
        let is_seen_from_afar = !has_a_simple_version && seen_from >= SEEN_FROM && reach >= LEAST_REACH;
        if is_seen_from_afar { lasting.push(placed) } else { near_only.push(placed) }
    }
    let far = standing.simple.iter().filter_map(|thing| return Some(city.placed(thing)?.0)).collect();
    let mut world = city.world;
    world.near_only = u32::try_from(near_only.len()).map_err(|_| return CodecError::new("too much stands in the city"))?;
    world.placed = near_only;
    world.placed.extend(lasting);
    world.far = far;
    world.water = lists.water.map(|path| return lists::text_of(source, &path)).transpose()?.map_or_else(Vec::new, |text| return water::faces(&text));
    if world.placed.is_empty()
    {
        return Err(CodecError::new("nothing stands anywhere in the game's lists"));
    }
    return Ok(world);
}

/// The world while it is put together. A model gets its number when the first of its things
/// is met.
struct City<'a>
{
    models: &'a Models,
    archived: &'a Archived,
    numbers: HashMap<u32, Option<u32>>,
    world: World,
}

impl City<'_>
{
    /// A thing with how far away the game shows it and how far it reaches. `None` for one
    /// that is not there by day or has no model.
    fn placed(&mut self, thing: &placements::Thing) -> Option<(Placed, f32, f32)>
    {
        let listed = self.models.of(thing.model)?;
        let number = match self.numbers.get(&thing.model)
        {
            Some(known) => (*known)?,
            None =>
            {
                let model = self.model(thing.model, listed);
                let number = model.and_then(|model| {
                    let number = u32::try_from(self.world.models.len()).ok()?;
                    self.world.models.push(model);
                    return Some(number);
                });
                self.numbers.insert(thing.model, number);
                number?
            }
        };
        return Some((Placed { model: number, place: thing.place, turn: thing.turn, ..Placed::default() }, listed.seen_from, listed.reach));
    }

    fn model(&self, hash: u32, listed: &lists::Listed) -> Option<Model>
    {
        if !listed.is_seen_by_day
        {
            return None;
        }
        let shape = match &listed.models
        {
            Some(file) => FilePlace { model: Some(hash), ..self.archived.find(file, MODELS)?.clone() },
            None => self.archived.find(&listed.name, MODEL)?.clone(),
        };
        let textures = self.models.texture_files(&listed.textures).into_iter().filter_map(|name| return self.archived.find(name, TEXTURES));
        let textures: Vec<String> = textures.map(FilePlace::to_text).collect();
        return Some(Model { shape: shape.to_text(), textures: textures.join(" "), middle: listed.middle, reach: listed.reach });
    }
}

/// The shapes at these places, in their order: as many of the first ones as are not too much
/// to hand over at once. A file that is no model has an empty shape. Triangles smaller than
/// `least` are left out.
///
/// # Errors
///
/// When an archive cannot be read.
pub fn city_shapes<S: FileSource>(source: &S, places: &[String], least: f32) -> Result<Vec<Shape>, CodecError>
{
    let mut opened: Option<(FilePlace, Option<ResourceData>)> = None;
    let (mut shapes, mut bytes) = (Vec::new(), 0_usize);
    for place in places
    {
        let place = FilePlace::from_text(place)?;
        if !opened.as_ref().is_some_and(|(there, _)| return there.is_in_the_same_file(&place))
        {
            // error: allow what is no resource has no shape, as said above
            let data = ResourceData::read(source, &place).ok();
            opened = Some((place.clone(), data));
        }
        let data = opened.as_ref().and_then(|(_, data)| return data.as_ref());
        let shape = data.and_then(|data| return drawable::shape(data, place.model, least)).unwrap_or_default();
        let own = shape.textures.iter().flat_map(|texture| return &texture.sizes).map(Vec::len).fold(0, usize::saturating_add);
        let corners = shape.places.len().saturating_mul(24).saturating_add(shape.faces.len().saturating_mul(16));
        bytes = bytes.saturating_add(own).saturating_add(corners);
        shapes.push(shape);
        if bytes >= MOST_BYTES
        {
            break;
        }
    }
    return Ok(shapes);
}

/// The textures at these places, in their order: as many of the first ones as are not too
/// much to hand over at once.
///
/// # Errors
///
/// When an archive cannot be read. A texture in a form that is not known is left out.
pub fn city_textures<S: FileSource>(source: &S, places: &[String]) -> Result<Vec<Vec<PackedTexture>>, CodecError>
{
    let (mut all, mut bytes) = (Vec::new(), 0_usize);
    for place in places
    {
        // error: allow what is no resource has no textures
        let own = textures::of_file(source, &FilePlace::from_text(place)?).unwrap_or_default();
        bytes = own.iter().flat_map(|texture| return &texture.sizes).fold(bytes, |sum, size| return sum.saturating_add(size.len()));
        all.push(own);
        if bytes >= MOST_BYTES
        {
            break;
        }
    }
    return Ok(all);
}
