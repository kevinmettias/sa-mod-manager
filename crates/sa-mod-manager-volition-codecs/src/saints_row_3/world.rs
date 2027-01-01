//! The city as it stands, for the view from above: every thing in its place, its shape and
//! its textures. The formats are in `docs/formats/saints-row-3-world.md`.
//!
//! The numbers of the game grow to the left of its map and downwards, and the second one is
//! the height. Here the first grows to the right, the second to the top of the map, and the
//! third is the height.

mod catalog;
mod frame;
mod mesh;
mod pictures;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::indexing_slicing)]
mod tests;
mod zone;

use std::collections::HashMap;

use sa_mod_manager_world_scene::{Model, PackedTexture, Placed, Shape, WaterFace, World};

use super::city_files::CityFiles;
use crate::saints_row_2::FileSource;

use catalog::{CITY_FROM_AFAR, CITY_FROM_NEAR, Catalog, Place};
use frame::{Materials, material_list};
use mesh::Part;
use pictures::Pictures;

pub(super) use catalog::{ALWAYS_THERE, CITY_FROM_AFAR as ALWAYS_THERE_ARCHIVE};
use zone::Zone;

pub const WORLD_CODEC: &str = "saints-row-3-saves.world";

/// About as much is handed over at once.
const MOST_BYTES: usize = 16 * 1024 * 1024;
/// How high the sea stands, and how far it goes on around the city, in metres.
const SEA_LEVEL: f32 = 0.0;
const SEA_REACH: f32 = 12_000.0;
/// What a model's files are called with all detail, and simplified once and twice.
const VERSIONS: [&str; 3] = ["", "~l1", "~l2"];

/// What changes when the files do that the city is made of: the size and the start of each.
///
/// # Errors
///
/// When an archive of the city is missing or cannot be read.
pub fn world_identity<S: FileSource>(source: &S) -> Result<Vec<Vec<u8>>, String>
{
    /// The head and the start of the index, which names every file with its size.
    const START: u64 = 0x1_0000;
    let files = CityFiles::find(source)?;
    let mut parts = Vec::new();
    for archive in [CITY_FROM_AFAR, CITY_FROM_NEAR].map(|name| return files.archive(name))
    {
        let length = source.archive_len(&archive)?.ok_or_else(|| return format!("the game folder has no `{archive}`"))?;
        parts.push([length.to_le_bytes().to_vec(), source.read_archive_range(&archive, 0, length.min(START))?].concat());
    }
    return Ok(parts);
}

/// A place of the game as the view from above has it.
fn as_seen([x, height, z]: [f32; 3]) -> [f32; 3]
{
    return [-x, -z, height];
}

/// The same for a turn. The view is a mirror image of the numbers of the game, so what turns
/// one way there turns the other way here.
fn turn_as_seen([x, y, z, real]: [f32; 4]) -> [f32; 4]
{
    return [x, z, -y, real];
}

/// Everything that stands in the city, and the sea around it.
///
/// # Errors
///
/// When the game has no city, or one of its files is not in the form that is known.
pub fn city_world<S: FileSource>(source: &S) -> Result<World, String>
{
    let catalog = Catalog::find(source)?;
    let mut city = City { source, pictures: Pictures::of(source, &catalog)?, catalog: &catalog, models: HashMap::new(), world: World::default() };
    let (mut near, mut far) = (Vec::new(), Vec::new());
    for square in catalog.squares()
    {
        near.extend(city.square(&square, "", &[VERSIONS[0], VERSIONS[1]])?);
        far.extend(city.square(&square, catalog::FROM_AFAR, &[VERSIONS[2]])?);
    }
    if near.is_empty() || far.is_empty()
    {
        return Err("the game has no city in its archives".to_string());
    }
    let mut world = city.world;
    world.near_only = u32::try_from(near.len()).map_err(|_| return "too much stands in the city".to_string())?;
    world.placed = near;
    world.far = far;
    world.water = sea();
    return Ok(world);
}

fn sea() -> Vec<WaterFace>
{
    let [left, right] = [-SEA_REACH, SEA_REACH];
    let corner = |x: f32, y: f32| return [x, y, SEA_LEVEL];
    return vec![
        WaterFace { corners: [corner(left, left), corner(right, left), corner(right, right)] },
        WaterFace { corners: [corner(left, left), corner(right, right), corner(left, right)] },
    ];
}

/// The world while it is put together.
struct City<'a, S>
{
    source: &'a S,
    catalog: &'a Catalog,
    pictures: Pictures,
    /// The number of each model that was met, by the name of its files; none for one that has
    /// no files.
    models: HashMap<String, Option<u32>>,
    world: World,
}

impl<S: FileSource> City<'_, S>
{
    /// All that stands in one square of the city: `end` is what its files have behind their
    /// names, and `versions` which of a model is wanted, the best one first.
    fn square(&mut self, square: &str, end: &str, versions: &[&str]) -> Result<Vec<Placed>, String>
    {
        let mut placed = Vec::new();
        let context = |name: &str| return format!("the square `{name}`");
        let ground = format!("s{square}{end}");
        if let Some((zone, places)) = self.zone(&ground)?
        {
            for (number, (thing, materials, part)) in zone.ground().map_err(|reason| return format!("{}: {reason}", context(&ground)))?.into_iter().enumerate()
            {
                let model = self.part_model(&format!("g{number}:{places}"), &[part], &materials)?;
                placed.extend(model.map(|model| return Placed { model, place: as_seen(thing.place), turn: turn_as_seen(thing.turn), ..Placed::default() }));
            }
        }
        let standing = format!("f{square}{end}");
        if let Some((zone, places)) = self.zone(&standing)?
        {
            if let Some((place, materials, parts)) = zone.joined().map_err(|reason| return format!("{}: {reason}", context(&standing)))?
            {
                let model = self.part_model(&format!("b:{places}"), &parts, &materials)?;
                placed.extend(model.map(|model| return Placed { model, place: as_seen(place), ..Placed::default() }));
            }
            let head = self.catalog.zone(&standing, catalog::ZONE_HEAD).ok_or_else(|| return format!("{} has no names", context(&standing)))?;
            let head = head.read(self.source, self.catalog)?;
            for (model, thing) in zone.things(&head).map_err(|reason| return format!("{}: {reason}", context(&standing)))?
            {
                let model = self.model(&model, versions)?;
                placed.extend(model.map(|model| return Placed { model, place: as_seen(thing.place), turn: turn_as_seen(thing.turn), ..Placed::default() }));
            }
        }
        return Ok(placed);
    }

    /// A zone, and where it and its raw data are.
    fn zone(&self, name: &str) -> Result<Option<(Zone, String)>, String>
    {
        let (Some(zone), Some(raw)) = (self.catalog.zone(name, catalog::ZONE), self.catalog.zone(name, catalog::ZONE_RAW)) else
        {
            return Ok(None);
        };
        return Ok(Some((Zone::new(zone.read(self.source, self.catalog)?), format!("{}:{}", zone.to_text(), raw.to_text()))));
    }

    fn add(&mut self, model: Model) -> Result<u32, String>
    {
        let number = u32::try_from(self.world.models.len()).map_err(|_| return "the city has too many models".to_string())?;
        self.world.models.push(model);
        return Ok(number);
    }

    /// A model made of some parts of a zone. None when nothing of it is seen.
    fn part_model(&mut self, shape: &str, parts: &[(Part<'_>, Vec<u32>)], materials: &Materials) -> Result<Option<u32>, String>
    {
        let Some((middle, reach)) = mesh::ball(parts.iter().map(|(part, _)| return part)) else
        {
            return Ok(None);
        };
        let seen = parts.iter().flat_map(|(part, list)| return part.materials(list)).filter_map(|material| return materials.of(material)?.picture.as_deref());
        let textures = self.pictures.places(seen);
        return self.add(Model { shape: shape.to_string(), textures, middle: as_seen(middle), reach }).map(Some);
    }

    /// The number of a model by the name that a zone has for it.
    fn model(&mut self, name: &str, versions: &[&str]) -> Result<Option<u32>, String>
    {
        let Some(stem) = name.strip_suffix(".lmeshx") else
        {
            return Ok(None);
        };
        let key = format!("{stem}{}", versions.first().copied().unwrap_or_default());
        if let Some(known) = self.models.get(&key)
        {
            return Ok(*known);
        }
        let files = versions.iter().find_map(|version| return self.catalog.model(&format!("{stem}{version}")));
        let number = match files
        {
            Some((file, raw)) =>
            {
                let bytes = file.read(self.source, self.catalog)?;
                match frame::model(&bytes)
                {
                    Ok(model) if !model.parts.is_empty() => self.part_model(&format!("m:{}:{}", file.to_text(), raw.to_text()), &model.parts, &model.materials)?,
                    // error: allow a model that is not in the form that is known is left out
                    Ok(_) | Err(_) => None,
                }
            }
            None => None,
        };
        self.models.insert(key, number);
        return Ok(number);
    }
}

/// The shapes at these places, in their order: as many of the first ones as are not too much
/// to hand over at once. Triangles smaller than `least` are left out.
///
/// # Errors
///
/// When there is no such place, or a file is not in the form that is known.
pub fn city_shapes<S: FileSource>(source: &S, names: &[String], least: f32) -> Result<Vec<Shape>, String>
{
    let catalog = Catalog::empty(source)?;
    let mut opened: Option<(String, Zone, Vec<u8>)> = None;
    let (mut shapes, mut bytes) = (Vec::new(), 0_usize);
    for name in names
    {
        let unknown = || return format!("`{name}` is no place of a shape");
        let (kind, places) = name.split_once(':').ok_or_else(unknown)?;
        if !opened.as_ref().is_some_and(|(there, _, _)| return there == places)
        {
            let (file, raw) = places.split_once(':').ok_or_else(unknown)?;
            let (file, raw) = (Place::from_text(file).ok_or_else(unknown)?, Place::from_text(raw).ok_or_else(unknown)?);
            opened = Some((places.to_string(), Zone::new(file.read(source, &catalog)?), raw.read(source, &catalog)?));
        }
        let Some((_, zone, raw)) = &opened else
        {
            return Err(unknown());
        };
        let mut shape = Shape::default();
        let mut add = |(part, list): &(Part<'_>, Vec<u32>), materials: &Materials| return part.add_to(&mut shape, raw, &material_list(list, materials), least);
        match kind.split_at_checked(1)
        {
            Some(("g", number)) =>
            {
                let ground = zone.ground()?;
                let (_, materials, part) = number.parse::<usize>().ok().and_then(|number| return ground.get(number)).ok_or_else(unknown)?;
                add(part, materials)?;
            }
            Some(("b", "")) =>
            {
                let (_, materials, parts) = zone.joined()?.ok_or_else(unknown)?;
                parts.iter().try_for_each(|part| return add(part, &materials))?;
            }
            Some(("m", "")) =>
            {
                let model = frame::model(zone.bytes())?;
                model.parts.iter().try_for_each(|part| return add(part, &model.materials))?;
            }
            _ => return Err(unknown()),
        }
        bytes = bytes.saturating_add(shape.places.len().saturating_mul(24)).saturating_add(shape.faces.len().saturating_mul(16));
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
/// When there is no such place, or a file is not in the form that is known.
pub fn city_textures<S: FileSource>(source: &S, names: &[String]) -> Result<Vec<Vec<PackedTexture>>, String>
{
    return pictures::read(source, &Catalog::empty(source)?, names);
}
