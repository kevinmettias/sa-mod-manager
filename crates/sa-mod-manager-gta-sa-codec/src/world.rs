//! The world as it stands in the game: which model is where, its shape and its textures.
//!
//! `data/gta.dat` names the lists of models (`.ide`) and of what stands where (`.ipl`);
//! most of the latter are in the main archive, in a form of their own. The formats are in
//! `docs/formats/gta-sa-world.md`.

mod model_lists;
mod standing;
mod water;

use std::collections::{BTreeMap, HashMap};

use sa_mod_manager_world_scene::{Model, PackedTexture, PixelForm, Shape, WaterFace, World};

use crate::archive::{Entry, ReadArchive, entries};
use crate::model_file;
use crate::texture_dictionary::textures;
use crate::{CodecError, MAIN_ARCHIVE};

use model_lists::{Listed, listed_models};
use standing::{Standing, Thing, binary_things, outside, text_things};

/// The file that names all the lists.
pub const WORLD_LISTS: &str = "data/gta.dat";
const WATER: &str = "data/water.dat";

const MODEL: &str = ".dff";
const TEXTURES: &str = ".txd";
const PLACEMENTS: &str = ".ipl";
/// What the archive's lists of what stands where have after the name of the text list
/// they belong to.
const STREAMED: &str = "_stream";

/// Direct3D 9's numbers for four plain bytes a pixel, with a fourth that says how solid
/// it is and without.
const WITH_ALPHA: [u8; 4] = [21, 0, 0, 0];
const WITHOUT_ALPHA: [u8; 4] = [22, 0, 0, 0];

type ReadFile<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// The files the world is made of, from the game's folder.
///
/// # Errors
///
/// When the game's list of lists is missing.
pub fn world_sources(read: ReadFile<'_>) -> Result<Vec<String>, CodecError>
{
    let lists = lists(read)?;
    let mut sources = vec![WORLD_LISTS.to_string(), WATER.to_string()];
    sources.extend(lists.models);
    sources.extend(lists.placements);
    return Ok(sources);
}

struct Lists
{
    models: Vec<String>,
    placements: Vec<String>,
}

fn lists(read: ReadFile<'_>) -> Result<Lists, CodecError>
{
    let bytes = read(WORLD_LISTS).ok_or_else(|| return CodecError::new(format!("`{WORLD_LISTS}` is missing")))?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let of = |kind: &str| {
        let named = text.lines().filter_map(|line| {
            let (first, path) = line.trim().split_once(char::is_whitespace)?;
            return first.eq_ignore_ascii_case(kind).then(|| return path.trim().replace('\\', "/").to_ascii_lowercase());
        });
        return named.collect::<Vec<_>>();
    };
    let placements = of("IPL").into_iter().filter(|path| return path.ends_with(PLACEMENTS));
    return Ok(Lists { models: of("IDE"), placements: placements.collect() });
}

/// Everything that stands in the world outside, by day.
///
/// # Errors
///
/// When the lists or the archive cannot be read, or nothing stands anywhere.
pub fn world(read: ReadFile<'_>, archive: ReadArchive<'_>) -> Result<World, CodecError>
{
    let lists = lists(read)?;
    let mut listed: HashMap<u32, Listed> = HashMap::new();
    for file in &lists.models
    {
        listed.extend(listed_models(&read(file).unwrap_or_default()));
    }
    let is_needed = |name: &str| return [MODEL, TEXTURES, PLACEMENTS].iter().any(|ending| return name.to_ascii_lowercase().ends_with(ending));
    let archived: BTreeMap<String, Entry> = entries(archive, is_needed)?.into_iter().map(|entry| return (entry.name.to_ascii_lowercase(), entry)).collect();
    let mut standing = Standing::default();
    for file in &lists.placements
    {
        let name = file.rsplit('/').next().and_then(|name| return name.strip_suffix(PLACEMENTS)).unwrap_or(file);
        let first = format!("{name}{STREAMED}");
        let streamed = archived.range(first.clone()..).take_while(|(own, _)| return own.starts_with(&first));
        let streamed = streamed.filter_map(|(_, entry)| return archive(entry.offset, entry.length)).flat_map(|bytes| return binary_things(&bytes));
        standing.add(outside(text_things(&read(file).unwrap_or_default()), streamed.collect()));
    }
    let models = |number: u32| return model(listed.get(&number)?, &archived, archive);
    let world = joined(&standing, models, water::faces(&read(WATER).unwrap_or_default()));
    if world.placed.is_empty()
    {
        return Err(CodecError::new("nothing stands anywhere in the game's lists"));
    }
    return Ok(world);
}

/// Give the models numbers of their own, in the order in which they are met.
fn joined(standing: &Standing, model: impl Fn(u32) -> Option<Model>, water: Vec<WaterFace>) -> World
{
    let mut models = Vec::new();
    let mut numbers: HashMap<u32, Option<u32>> = HashMap::new();
    let mut placed = |things: &[Thing]| {
        let known = things.iter().filter_map(|thing| {
            let number = *numbers.entry(thing.model).or_insert_with(|| {
                let number = u32::try_from(models.len()).ok()?;
                models.push(model(thing.model)?);
                return Some(number);
            });
            return Some(thing.placed(number?));
        });
        return known.collect();
    };
    let (near, far) = (placed(&standing.near), placed(&standing.far));
    return World { models, placed: near, near_only: 0, far, water };
}

fn model(listed: &Listed, archived: &BTreeMap<String, Entry>, archive: ReadArchive<'_>) -> Option<Model>
{
    if !listed.is_seen_by_day
    {
        return None;
    }
    let shape = archived.get(&format!("{}{MODEL}", listed.name))?;
    let (middle, reach) = model_file::ball(shape.length, |start, length| return archive(shape.offset.checked_add(u64::try_from(start).ok()?)?, length))?;
    let textures = archived.get(&format!("{}{TEXTURES}", listed.textures)).map_or_else(String::new, place_of);
    return Some(Model { shape: place_of(shape), textures, middle, reach });
}

/// Where a file lies in the archive, as text: that is how a model is asked for.
fn place_of(entry: &Entry) -> String
{
    return format!("{}:{}", entry.offset, entry.length);
}

fn at_place(place: &str, archive: ReadArchive<'_>) -> Option<Vec<u8>>
{
    let (offset, length) = place.split_once(':')?;
    return archive(offset.parse().ok()?, length.parse().ok()?);
}

fn unknown_place(place: &str) -> CodecError
{
    return CodecError::new(format!("`{MAIN_ARCHIVE}` has nothing at `{place}`"));
}

/// The shapes at these places of the archive, in their order.
///
/// # Errors
///
/// When the archive has nothing there. A file that is no model has an empty shape.
pub fn model_shapes(places: &[String], archive: ReadArchive<'_>) -> Result<Vec<Shape>, CodecError>
{
    let shape = |place: &String| return at_place(place, archive).map(|bytes| return model_file::shape(&bytes).unwrap_or_default()).ok_or_else(|| return unknown_place(place));
    return places.iter().map(shape).collect();
}

/// The textures of the dictionaries at these places of the archive, in their order.
///
/// # Errors
///
/// When the archive has nothing there. A texture in a form that is not known is left out.
pub fn model_textures(places: &[String], archive: ReadArchive<'_>) -> Result<Vec<Vec<PackedTexture>>, CodecError>
{
    let packed = |place: &String| {
        let bytes = at_place(place, archive).ok_or_else(|| return unknown_place(place))?;
        let there = textures(&bytes).unwrap_or_default().into_iter().filter_map(|texture| {
            let form = match &texture.format
            {
                b"DXT1" => PixelForm::Dxt1,
                b"DXT3" => PixelForm::Dxt3,
                b"DXT5" => PixelForm::Dxt5,
                &(WITH_ALPHA | WITHOUT_ALPHA) => PixelForm::Bgra,
                _ => return None,
            };
            return Some(PackedTexture {
                name: texture.name.to_ascii_lowercase(),
                width: texture.width,
                height: texture.height,
                form,
                is_open: texture.is_open && texture.format != WITHOUT_ALPHA,
                sizes: texture.sizes().into_iter().map(<[u8]>::to_vec).collect(),
            });
        });
        return Ok(there.collect());
    };
    return places.iter().map(packed).collect();
}
