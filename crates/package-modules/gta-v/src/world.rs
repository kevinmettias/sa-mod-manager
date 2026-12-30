//! The world of GTA V in the three dimensions of the satellite view: what the map files place,
//! the drawables their model hashes name, and the textures. The archives are scanned without
//! their index; each shape and texture is named by where it lies (`archive:block:inner:name`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use sa_mod_manager_gta_v_codec::{Drawable, DrawablePlace, Placement, mesh_texture_names_for, model_hash, packed_texture, read_archive_drawable_places, scan_archive, shape_of, textures_in_dictionary_at};
use sa_mod_manager_wasm_codec_guest::answers::{shapes_response, textures_response, world_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::{contained_file_size, read_contained_range};
use sa_mod_manager_wasm_codec_guest::request::names;
use sa_mod_manager_world_scene::{Model, PackedTexture, Placed, Shape, World};
use serde_json::{Value, json};

/// The archives of the game that hold the world's models and textures. Only the first is
/// read while the codec is tried; the other districts' archives come after it.
const ARCHIVES: &[&str] = &["x64e.rpf", "x64f.rpf", "x64i.rpf", "x64j.rpf", "x64k.rpf", "x64l.rpf", "x64q.rpf", "x64r.rpf", "x64s.rpf", "x64t.rpf", "x64u.rpf"];
/// The most of the shapes or textures that one answer hands over; the host asks again for the rest.
const MOST_BYTES: usize = 16 * 1024 * 1024;

fn read_in(archive: &str, offset: u64, length: usize) -> Option<Vec<u8>>
{
    return read_contained_range(archive, offset, length);
}

/// Whatever sizes the archives that are there have: another text when they change.
pub(crate) fn source_identity() -> Value
{
    let sizes: Vec<(String, Option<u64>)> = ARCHIVES.iter().map(|archive| return ((*archive).to_string(), contained_file_size(archive))).collect();
    return json!({ "identity": format!("gta-v.world {sizes:?}") });
}

pub(crate) fn world() -> Value
{
    // One pass over each archive for what the map files place and the names of every texture;
    // the things the archives place by their hashes are collected first, so that the second
    // pass reads only their drawables.
    let mut placements: Vec<Placement> = Vec::new();
    let mut texture_at: BTreeMap<String, (String, u64, String)> = BTreeMap::new();
    for archive in ARCHIVES
    {
        let Some(size) = contained_file_size(archive) else
        {
            continue;
        };
        let scan = scan_archive(size, &mut |offset, length| return read_in(archive, offset, length));
        placements.extend(scan.placements);
        for texture in scan.textures
        {
            texture_at.entry(texture.name.to_ascii_lowercase()).or_insert(((*archive).to_string(), texture.block, texture.name));
        }
    }
    if placements.is_empty()
    {
        refuse("no archive of this install holds the map files of the world".to_string());
    }
    let needed: BTreeSet<u32> = placements.iter().filter(|placement| return !(placement.is_parking && placement.model == 0)).map(|placement| return placement.model).collect();
    let mut places: Vec<(String, DrawablePlace)> = Vec::new();
    for archive in ARCHIVES
    {
        let Some(size) = contained_file_size(archive) else
        {
            continue;
        };
        let found = read_archive_drawable_places(size, &mut |offset, length| return read_in(archive, offset, length), &mut |name| return needed.contains(&model_hash(name)));
        // A reflection proxy is a giant helper mesh for the game's own reflections (kilometres wide),
        // not something that stands in the world; drawing it would cover whole districts.
        let standing = found.into_iter().filter(|place| return !place.drawable.name.to_ascii_lowercase().ends_with("_reflproxy"));
        places.extend(standing.map(|place| return ((*archive).to_string(), place)));
    }
    let world = assemble(&placements, &places, &texture_at).unwrap_or_else(|reason| refuse(reason));
    return world_response(&world);
}

/// The world of the things whose drawable was read, each model named by where its drawable
/// lies and wearing the texture chosen for it among the names the scan found.
fn assemble(placements: &[Placement], places: &[(String, DrawablePlace)], texture_at: &BTreeMap<String, (String, u64, String)>) -> Result<World, String>
{
    let all_names: Vec<&str> = texture_at.keys().map(String::as_str).collect();
    let mut world = World::default();
    // A model hash may be held by several drawables (LOD levels, or a dictionary whose children
    // share a name): the one with the most corners stands for it.
    let mut index_of: BTreeMap<u32, (u32, usize)> = BTreeMap::new();
    for (archive, place) in places
    {
        let hash = model_hash(&place.drawable.name);
        let corners: usize = place.drawable.meshes.iter().map(|mesh| return mesh.corners.len()).sum();
        if index_of.get(&hash).is_some_and(|&(_, best)| return corners <= best)
        {
            continue;
        }
        let picks = mesh_texture_names_for(&place.drawable.name, &place.drawable, &all_names);
        let mesh_names: Vec<String> = picks
            .iter()
            .map(|pick| return pick.map_or_else(String::new, |key| return texture_at.get(key).map_or_else(|| return key.to_string(), |(_, _, name)| return name.clone())))
            .collect();
        let mut distinct: Vec<&str> = Vec::new();
        let mut texture_places: Vec<String> = Vec::new();
        for pick in picks.iter().flatten()
        {
            if distinct.contains(pick)
            {
                continue;
            }
            distinct.push(pick);
            if let Some((other, block, name)) = texture_at.get(*pick)
            {
                texture_places.push(format!("{other}:{block}:{name}"));
            }
        }
        let (middle, reach) = bounds(&place.drawable);
        let model = Model { shape: format!("{archive}:{}:{}:{}", place.block, place.inner, mesh_names.join(",")), textures: texture_places.join(" "), middle, reach };
        match index_of.get(&hash)
        {
            Some(&(number, _)) =>
            {
                if let Some(slot) = world.models.get_mut(usize::try_from(number).unwrap_or(usize::MAX))
                {
                    *slot = model;
                }
                index_of.insert(hash, (number, corners));
            }
            None =>
            {
                let number = u32::try_from(world.models.len()).unwrap_or(u32::MAX);
                world.models.push(model);
                index_of.insert(hash, (number, corners));
            }
        }
    }
    for placement in placements
    {
        if placement.is_parking && placement.model == 0
        {
            continue;
        }
        if let Some(&(model, _)) = index_of.get(&placement.model)
        {
            world.placed.push(Placed { model, place: placement.place, turn: [0.0, 0.0, 0.0, 1.0] });
        }
    }
    if world.models.is_empty() || world.placed.is_empty()
    {
        return Err("the archives of this install hold none of the drawables the map files place".to_string());
    }
    return Ok(world);
}

fn bounds(drawable: &Drawable) -> ([f32; 3], f32)
{
    let places = drawable.meshes.iter().flat_map(|mesh| return mesh.corners.iter()).map(|corner| return corner.place);
    let Some(first) = places.clone().next() else
    {
        return ([0.0; 3], 0.0);
    };
    let (least, most) = places.fold((first, first), |(least, most), place| return ([least[0].min(place[0]), least[1].min(place[1]), least[2].min(place[2])], [most[0].max(place[0]), most[1].max(place[1]), most[2].max(place[2])]));
    let middle = [f32::midpoint(least[0], most[0]), f32::midpoint(least[1], most[1]), f32::midpoint(least[2], most[2])];
    let reach = (most[0] - least[0]).hypot(most[1] - least[1]).hypot(most[2] - least[2]) * 0.5;
    return (middle, reach);
}

/// `archive:block:inner:texture` as a model's shape places it.
fn parse_shape(name: &str) -> Option<(String, u64, usize, String)>
{
    let mut parts = name.splitn(4, ':');
    let archive = parts.next()?.to_string();
    let block = parts.next()?.parse().ok()?;
    let inner = parts.next()?.parse().ok()?;
    let texture = parts.next().unwrap_or_default().to_string();
    return Some((archive, block, inner, texture));
}

/// `archive:block:texture` as a model's texture places it.
fn parse_texture(name: &str) -> Option<(String, u64, String)>
{
    let mut parts = name.splitn(3, ':');
    let archive = parts.next()?.to_string();
    let block = parts.next()?.parse().ok()?;
    let texture = parts.next()?.to_string();
    return Some((archive, block, texture));
}

pub(crate) fn shapes(request: &Value) -> Value
{
    let names = names(request).unwrap_or_default();
    let mut shapes: Vec<Shape> = Vec::new();
    let mut bytes = 0usize;
    for name in &names
    {
        let Some((archive, block, inner, texture)) = parse_shape(name) else
        {
            shapes.push(Shape::default());
            continue;
        };
        let Some(size) = contained_file_size(&archive) else
        {
            shapes.push(Shape::default());
            continue;
        };
        let Some(drawable) = sa_mod_manager_gta_v_codec::drawable_in_resource(size, &mut |offset, length| return read_in(&archive, offset, length), block, inner) else
        {
            shapes.push(Shape::default());
            continue;
        };
        let shape = shape_of(&drawable, &texture);
        bytes = bytes.saturating_add(shape.places.len().saturating_mul(24)).saturating_add(shape.faces.len().saturating_mul(16));
        shapes.push(shape);
        if bytes >= MOST_BYTES
        {
            break;
        }
    }
    return shapes_response(&shapes);
}

pub(crate) fn textures(request: &Value) -> Value
{
    let names = names(request).unwrap_or_default();
    let mut answer: Vec<Vec<PackedTexture>> = Vec::with_capacity(names.len());
    let mut cache: HashMap<(String, u64), HashMap<String, PackedTexture>> = HashMap::new();
    let mut bytes = 0usize;
    for name in &names
    {
        let number = answer.len();
        answer.push(Vec::new());
        let Some((archive, block, texture_name)) = parse_texture(name) else
        {
            continue;
        };
        let key = (archive.clone(), block);
        if !cache.contains_key(&key)
        {
            let wanted: BTreeSet<String> = names.iter().filter_map(|other| return parse_texture(other)).filter(|(other, at, _)| return *other == archive && *at == block).map(|(_, _, name)| return name).collect();
            let Some(size) = contained_file_size(&archive) else
            {
                cache.insert(key.clone(), HashMap::new());
                continue;
            };
            let found = textures_in_dictionary_at(size, &mut |offset, length| return read_in(&archive, offset, length), block, &mut |name| return wanted.contains(name));
            cache.insert(key.clone(), found.into_iter().map(|texture| return (texture.name.clone(), packed_texture(&texture))).collect());
        }
        if let Some(packed) = cache.get(&key).and_then(|textures| return textures.get(&texture_name))
        {
            bytes = bytes.saturating_add(packed.sizes.iter().map(Vec::len).fold(0, usize::saturating_add));
            answer[number].push(packed.clone());
        }
        if bytes >= MOST_BYTES
        {
            break;
        }
    }
    return textures_response(&answer);
}
