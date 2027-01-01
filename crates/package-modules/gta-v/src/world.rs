//! The world of GTA V in the three dimensions of the satellite view: what the map files place,
//! the drawables their model hashes name, and the textures. The archives are looked through
//! without their index, each of them for a survey of its own; each shape and texture is named by
//! where it lies (`archive:block:inner:names`).

use std::collections::{BTreeSet, HashMap};

use sa_mod_manager_gta_v_codec::{ArchiveReader, DICTIONARY_LIMIT, SURVEY_FORM, Survey, packed_textures, shape_with_masks};
use sa_mod_manager_wasm_codec_guest::answers::{shapes_response, survey_response, surveys_wanted, textures_response, world_response};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::{contained_file_size, read_contained_range, read_deflate, survey as made_survey};
use sa_mod_manager_wasm_codec_guest::request::{least, longest, names};
use sa_mod_manager_world_scene::{PackedTexture, Shape};
use serde_json::{Value, json};

use crate::world_assembly::put_together;

/// The archives of the game itself that hold a part of its world. Those of its updates only add
/// to it what the story or GTA Online brings. Among textures of the same size the first one is
/// taken, so the districts come before what is used everywhere.
const ARCHIVES: [&str; 18] = [
    "x64e.rpf", "x64f.rpf", "x64i.rpf", "x64j.rpf", "x64k.rpf", "x64l.rpf", "x64q.rpf", "x64r.rpf", "x64s.rpf", "x64t.rpf", "x64u.rpf",
    "x64g.rpf", "x64h.rpf", "x64m.rpf", "x64n.rpf", "x64o.rpf", "x64p.rpf", "x64c.rpf",
];
/// What this one places is North Yankton, where only the first mission of the story is. It has
/// a good part of what is used everywhere besides.
const PROLOGUE: &str = "x64c.rpf";
/// The most of the shapes or textures that one answer hands over; the host asks again for the rest.
const MOST_BYTES: usize = 16 * 1024 * 1024;

/// The maps that say how the ground is mixed are kept for the next shapes up to this size.
const MOST_MASKS: usize = 32 * 1024 * 1024;

/// Whatever sizes the archives that are there have: another text when they change.
pub(crate) fn source_identity() -> Value
{
    let sizes: Vec<(&str, Option<u64>)> = ARCHIVES.iter().map(|archive| return (*archive, contained_file_size(archive))).collect();
    return json!({ "identity": format!("gta-v.world {SURVEY_FORM} {sizes:?}") });
}

/// An archive as the codec looks through it.
struct Opened
{
    name: &'static str,
    size: u64,
    resource: Resource,
}

impl ArchiveReader for Opened
{
    fn size(&self) -> u64
    {
        return self.size;
    }

    fn read(&mut self, offset: u64, length: usize) -> Option<Vec<u8>>
    {
        return read_contained_range(self.name, offset, length);
    }

    fn unpack(&mut self, block: u64, limit: usize) -> Option<&[u8]>
    {
        return self.resource.read(self.name, block, limit);
    }
}

/// The world itself, once all archives have a survey. They have thirty gigabytes, so the host
/// asks for several at a time and keeps each of them.
pub(crate) fn world(request: &Value) -> Value
{
    let number = |field: &str| return request.get(field).and_then(Value::as_u64).and_then(|number| return usize::try_from(number).ok());
    if let Some(name) = number("survey").and_then(|number| return ARCHIVES.get(number))
    {
        return survey_response(survey_of(name).to_bytes());
    }
    if number("surveyed").is_none()
    {
        return surveys_wanted(ARCHIVES.len(), SURVEY_FORM);
    }
    let read = |(number, name): (usize, &&'static str)| {
        let survey = made_survey(number).and_then(|bytes| return Survey::from_bytes(&bytes));
        return (*name, survey.unwrap_or_else(|| refuse(format!("the survey of {name} cannot be read"))));
    };
    let mut surveys: Vec<(&str, Survey)> = ARCHIVES.iter().enumerate().map(read).collect();
    for (_, survey) in surveys.iter_mut().filter(|(name, _)| return *name == PROLOGUE)
    {
        survey.maps.clear();
    }
    if surveys.iter().all(|(_, survey)| return survey.maps.is_empty())
    {
        refuse("no archive of this install holds the map files of the world".to_string());
    }
    let world = put_together(&surveys);
    if world.models.is_empty() || world.placed.is_empty()
    {
        refuse("the archives of this install hold none of the models the map files place".to_string());
    }
    return world_response(&world);
}

/// What an archive holds of the world: nothing when it is not there.
fn survey_of(name: &'static str) -> Survey
{
    let Some(size) = contained_file_size(name) else
    {
        return Survey::default();
    };
    return Survey::of_archive(&mut Opened { name, size, resource: Resource::default() }).unwrap_or_else(|reason| refuse(format!("{name}: {reason}")));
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

/// A model and its neighbours in a drawable dictionary share a stream.
/// Reuse both the unpacking space and the last successful read in this call.
#[derive(Default)]
struct Resource
{
    buffer: Vec<u8>,
    last: Option<(String, u64, usize)>,
}

impl Resource
{
    fn read(&mut self, archive: &str, block: u64, limit: usize) -> Option<&[u8]>
    {
        if let Some((file, at, length)) = &self.last
            && file == archive && *at == block
        {
            return self.buffer.get(..*length);
        }
        self.last = None;
        // Retain the larger allocation for the rest of this batch.
        let packed = packed_at(block)?;
        let length = read_deflate(archive, packed, 0, &mut self.buffer).filter(|length| return *length <= limit)?;
        if length > self.buffer.len()
        {
            self.buffer.resize(length, 0);
            read_deflate(archive, packed, 0, &mut self.buffer)?;
        }
        self.last = Some((archive.to_string(), block, length));
        return self.buffer.get(..length);
    }
}

/// Where the stream of the resource on a block begins, and how far it reaches at most.
fn packed_at(block: u64) -> Option<(u64, u64)>
{
    return Some((block.checked_add(16)?, u64::try_from(DICTIONARY_LIMIT).ok()?));
}

/// The sheets of a dictionary that are wanted. Only their pixels leave the host.
fn sheets(archive: &str, block: u64, wanted: &mut dyn FnMut(&str) -> bool, longest: Option<u32>) -> Vec<PackedTexture>
{
    let Some(packed) = packed_at(block) else
    {
        return Vec::new();
    };
    let mut read = |start: usize, length: usize| {
        let mut bytes = vec![0; length];
        let there = read_deflate(archive, packed, start, &mut bytes)?;
        bytes.truncate(there);
        return Some(bytes);
    };
    return packed_textures(&mut read, wanted, longest);
}

pub(crate) fn shapes(request: &Value) -> Value
{
    let (names, least) = (names(request).unwrap_or_default(), least(request));
    let mut shapes: Vec<Shape> = Vec::new();
    let mut resource = Resource::default();
    let mut masks: Vec<PackedTexture> = Vec::new();
    let mut held = 0usize;
    let mut bytes = 0usize;
    for name in &names
    {
        let mut parts = name.split('|');
        let Some((archive, block, inner, texture)) = parts.next().and_then(parse_shape) else
        {
            shapes.push(Shape::default());
            continue;
        };
        // A control map commonly covers many chunks of one mountain.
        // Share its packed blocks across the batch, outside the color atlas.
        if held >= MOST_MASKS
        {
            masks.clear();
            held = 0;
        }
        for (file, at, key) in parts.take(64).filter_map(parse_texture)
        {
            if held >= MOST_MASKS || masks.iter().any(|known| return known.name.eq_ignore_ascii_case(&key))
            {
                continue;
            }
            if let Some(mask) = sheets(&file, at, &mut |name| return name == key, None).into_iter().next()
            {
                held = held.saturating_add(mask.sizes.first().map_or(0, Vec::len));
                masks.push(mask);
            }
        }
        let Some(shape) = resource.read(&archive, block, DICTIONARY_LIMIT).and_then(|data| return shape_with_masks(data, inner, (&texture, &masks), least)) else
        {
            shapes.push(Shape::default());
            continue;
        };
        let local_bytes = shape.textures.iter().flat_map(|texture| return texture.sizes.iter()).map(Vec::len).fold(0, usize::saturating_add);
        bytes = bytes.saturating_add(local_bytes).saturating_add(shape.places.len().saturating_mul(24)).saturating_add(shape.faces.len().saturating_mul(16));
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
    let (names, longest) = (names(request).unwrap_or_default(), longest(request));
    let mut answer: Vec<Vec<PackedTexture>> = Vec::with_capacity(names.len());
    let mut cache: HashMap<(String, u64), HashMap<String, PackedTexture>> = HashMap::new();
    let mut groups: HashMap<(String, u64), BTreeSet<String>> = HashMap::new();
    for (archive, block, texture) in names.iter().filter_map(|name| return parse_texture(name))
    {
        groups.entry((archive, block)).or_default().insert(texture);
    }
    let mut bytes = 0usize;
    for name in &names
    {
        answer.push(Vec::new());
        let Some((archive, block, texture_name)) = parse_texture(name) else
        {
            continue;
        };
        let key = (archive.clone(), block);
        if !cache.contains_key(&key)
        {
            let wanted = groups.remove(&key).unwrap_or_default();
            let found = sheets(&archive, block, &mut |name| return wanted.contains(name), longest);
            cache.insert(key.clone(), found.into_iter().map(|texture| return (texture.name.clone(), texture)).collect());
        }
        if let (Some(packed), Some(own)) = (cache.get(&key).and_then(|textures| return textures.get(&texture_name)), answer.last_mut())
        {
            bytes = bytes.saturating_add(packed.sizes.iter().map(Vec::len).fold(0, usize::saturating_add));
            own.push(packed.clone());
        }
        if bytes >= MOST_BYTES
        {
            break;
        }
    }
    return textures_response(&answer);
}
