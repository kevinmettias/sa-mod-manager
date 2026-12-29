//! The city as it stands, for the view from above: every object in its place, its shape
//! and its textures.
//!
//! The numbers of the game grow to the left of its map and downwards, and the second one
//! is the height. Here the first grows to the right, the second to the top of the map, and
//! the third is the height.

use std::collections::BTreeSet;

use sa_mod_manager_world_scene::{Face, Model, PackedTexture, Placed, Shape, Surface, WaterFace, World};

use super::super::texture_pack::{Holes, packed_textures};
use super::super::vpp::{EffectiveFiles, FileSource};
use super::model::{CityModel, Object, Piece, RawStrip};
use super::sea::SEA_LEVEL;
use super::{CORNER_FILE, MODEL_FILE, PART_NAME, identity_of, part_file};

pub const WORLD_CODEC: &str = "saints-row-2.world";

const HEADER_FILE: &str = "peg_pc";
const PIXEL_FILE: &str = "g_peg_pc";
/// The packages with what the parts of the city share, the one that has the most first.
const SHARED: [&str; 2] = ["sr2_alwaysload_user", "always_loaded"];
/// How the names of all these files begin.
const BEGINNINGS: [&str; 3] = [PART_NAME, SHARED[0], SHARED[1]];

/// The programs that draw what has holes in it, by the numbers the game knows them by:
/// leaves, stains, stickers and glass. The most common form of pixels has holes in other
/// textures too, where nobody is meant to see any.
const OPEN_SHADERS: [u32; 4] = [0x928f_190b, 0x599f_1c05, 0x1efd_0a0b, 0xedfa_b65b];
/// Fences, wires and litter are drawn like walls, and have holes all the same.
const OPEN_TEXTURES: &[&str] = &["chainlink", "barbwire", "fence_", "grate", "railing", "wires", "debris"];
/// The programs that draw stones, tiles and shingles. There the fourth number of a pixel
/// says how much it shines, and not how solid it is.
const SHINING_SHADERS: [u32; 2] = [0x78f6_3991, 0x42fd_a394];

/// The pixels of the game are brighter than what it shows, which it darkens by its own
/// light: this much of them is left, of 255.
const DAYLIGHT: u8 = 168;

/// Textures of light and shade, which are no things, of water, which lies in the sea, and of
/// the simple blocks that stand for a part of the city seen from far away.
const UNSEEN_TEXTURES: &[&str] = &["shadow", "shd_", "lighting", "glow", "godray", "beam", "fog", "cloud", "wave", "ds_water", "missing", "proxy"];
/// The same for whole objects.
const UNSEEN_OBJECTS: &[&str] = &["_sdw", "_shd", "wavekiller", "proxy", "lightbeam", "godray"];

/// Before the name of a texture that has holes, and of one that has none whatever its pixels
/// say. The same pixels can be the one thing here and the other there.
const OPEN: &str = "~";
const SOLID: &str = "=";

/// A texture is handed over no larger than this along a side: closer than that the view
/// from above does not come.
const LONGEST_SIDE: u16 = 256;
/// About as much is handed over at once.
const MOST_BYTES: usize = 16 * 1024 * 1024;

/// Ponds have a picture of ripples as their first texture, which says how the light is bent
/// and not which colour it has. This is the colour of the water, and how much of the ground
/// it hides.
const POND: [u8; 4] = [62, 98, 112, 214];

/// How far the sea goes on around the city, in metres.
const SEA_REACH: f32 = 12_000.0;

/// What changes when the files do that the city is made of.
///
/// # Errors
///
/// When an archive of the game cannot be read.
pub fn world_identity<S: FileSource>(source: &S) -> Result<String, String>
{
    return identity_of(source, &BEGINNINGS, is_of_the_world);
}

fn is_of_the_world(name: &str) -> bool
{
    let is_shared = || return name.rsplit_once('.').is_some_and(|(stem, ending)| return SHARED.contains(&stem) && (ending == HEADER_FILE || ending == PIXEL_FILE));
    return part_file(name).is_some_and(|(_, ending)| return [MODEL_FILE, CORNER_FILE, HEADER_FILE, PIXEL_FILE].contains(&ending)) || is_shared();
}

/// A place of the game as the view from above has it.
fn as_seen([x, height, z]: [f32; 3]) -> [f32; 3]
{
    return [-x, -z, height];
}

/// The files of the city, found in one go.
struct City<'source, S>
{
    files: EffectiveFiles<'source, S>,
}

impl<'source, S: FileSource> City<'source, S>
{
    fn find(source: &'source S) -> Result<Self, String>
    {
        return Ok(Self { files: EffectiveFiles::find_beginning(source, &BEGINNINGS, is_of_the_world)? });
    }

    /// The numbers of the parts, each with both of its files.
    fn parts(&self) -> Vec<String>
    {
        let has = |number: &str, ending: &str| return self.files.places().contains_key(&format!("{PART_NAME}{number}.{ending}"));
        let numbers: BTreeSet<&str> = self.files.places().keys().filter_map(|name| return Some(part_file(name)?.0)).collect();
        return numbers.into_iter().filter(|number| return has(number, MODEL_FILE) && has(number, CORNER_FILE)).map(str::to_string).collect();
    }

    fn read(&self, number: &str, ending: &str) -> Result<Vec<u8>, String>
    {
        return self.files.read(&format!("{PART_NAME}{number}.{ending}"));
    }
}

fn model_of<'file>(number: &str, file: &'file [u8]) -> Result<CityModel<'file>, String>
{
    return CityModel::read(file).map_err(|reason| return format!("`{PART_NAME}{number}.{MODEL_FILE}`: {reason}"));
}

/// Everything that stands in the city, and the sea around it.
///
/// # Errors
///
/// When the game has no city, or one of its files is not in the form that is known.
pub fn city_world<S: FileSource>(source: &S) -> Result<World, String>
{
    let city = City::find(source)?;
    let mut world = World { water: sea(), ..World::default() };
    for number in city.parts()
    {
        let file = city.read(&number, MODEL_FILE)?;
        let model = model_of(&number, &file)?;
        for (index, object) in model.objects.iter().enumerate().filter(|(_, object)| return is_seen(object))
        {
            let ([a, b, c], [d, e, f]) = (as_seen(object.least), as_seen(object.greatest));
            let middle = [(a + d) / 2.0, (b + e) / 2.0, (c + f) / 2.0];
            let reach = ((d - a).powi(2) + (e - b).powi(2) + (f - c).powi(2)).sqrt() / 2.0;
            if !reach.is_finite() || model.pieces(object).is_empty()
            {
                continue;
            }
            let own = u32::try_from(world.models.len()).map_err(|_| return "the city has too many objects".to_string())?;
            world.models.push(Model { shape: format!("{number}.{index}"), textures: number.clone(), middle, reach });
            // The corners are handed over in their places already.
            world.placed.push(Placed { model: own, place: [0.0; 3], turn: [0.0, 0.0, 0.0, 1.0] });
        }
    }
    if world.models.is_empty()
    {
        return Err("the game has no city in its archives".to_string());
    }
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

fn is_seen(object: &Object<'_>) -> bool
{
    let name = object.name.to_ascii_lowercase();
    return !name.starts_with("shd") && !UNSEEN_OBJECTS.iter().any(|word| return name.contains(word));
}

/// Whether a texture says which way a surface looks at each place, by its name.
fn is_of_ripples(stem: &str) -> bool
{
    return stem.contains("_n_") || ["_n", "_nm", "_norm"].iter().any(|ending| return stem.ends_with(ending));
}

/// What a piece looks like; none for one that is not seen.
fn surface_of(model: &CityModel<'_>, piece: &Piece) -> Option<Surface>
{
    let stem = stem_of(model.textures.get(model.texture_of(piece)?)?);
    if is_of_ripples(&stem)
    {
        return Some(Surface { color: POND, ..Surface::default() });
    }
    return Some(Surface { texture: texture_name(model, piece, stem)?, color: [DAYLIGHT, DAYLIGHT, DAYLIGHT, u8::MAX], is_solid: false });
}

/// The name of the texture of a piece as its surface has it; none for one that is not seen.
fn texture_name(model: &CityModel<'_>, piece: &Piece, stem: String) -> Option<String>
{
    let has = |words: &[&str]| return words.iter().any(|word| return stem.contains(word));
    if has(UNSEEN_TEXTURES)
    {
        return None;
    }
    return Some(match model.shader_of(piece)?
    {
        shader if SHINING_SHADERS.contains(&shader) => format!("{SOLID}{stem}"),
        shader if OPEN_SHADERS.contains(&shader) || has(OPEN_TEXTURES) => format!("{OPEN}{stem}"),
        _ => stem,
    });
}

/// The shapes of these objects, in their order: as many of the first ones as are in one part
/// of the city and are not too many to hand over at once. Triangles that are smaller than
/// `least` are left out: seen from afar they are two in three.
///
/// # Errors
///
/// When there is no such object, or a file is not in the form that is known.
pub fn city_shapes<S: FileSource>(source: &S, names: &[String], least: f32) -> Result<Vec<Shape>, String>
{
    let Some((number, _)) = names.first().and_then(|name| return name.split_once('.')) else
    {
        return Ok(Vec::new());
    };
    let city = City::find(source)?;
    let (file, corners) = (city.read(number, MODEL_FILE)?, city.read(number, CORNER_FILE)?);
    let model = model_of(number, &file)?;
    let own = names.iter().map_while(|name| return name.strip_prefix(number)?.strip_prefix('.'));
    let (mut shapes, mut bytes, mut numbers) = (Vec::new(), 0_usize, Numbers::new());
    for index in own
    {
        let object = index.parse::<usize>().ok().and_then(|index| return model.objects.get(index));
        let object = object.ok_or_else(|| return format!("the part {number} of the city has no object {index}"))?;
        let shape = shape_of(&model, object, &corners, (least, &mut numbers));
        bytes = bytes.saturating_add(shape.places.len().saturating_mul(24)).saturating_add(shape.faces.len().saturating_mul(16));
        shapes.push(shape);
        if bytes >= MOST_BYTES
        {
            break;
        }
    }
    return Ok(shapes);
}

/// The numbers that the corners of a piece have in the shape that is made, by the numbers
/// they have in the file. It is the same table for all pieces: each entry says which piece it
/// is of.
struct Numbers
{
    of: Vec<(u32, u32)>,
    piece: u32,
}

impl Numbers
{
    fn new() -> Self
    {
        return Self { of: vec![(0, 0); usize::from(u16::MAX).saturating_add(1)], piece: 0 };
    }

    fn begin_a_piece(&mut self)
    {
        self.piece = self.piece.saturating_add(1);
    }

    /// The number of a corner, which `add` gives to one that has none yet.
    fn number_of(&mut self, corner: u16, add: impl FnOnce() -> Option<u32>) -> Option<u32>
    {
        let (piece, number) = self.of.get_mut(usize::from(corner))?;
        if *piece != self.piece
        {
            *number = add()?;
            *piece = self.piece;
        }
        return Some(*number);
    }
}

/// The triangles of an object that are seen. A piece whose corners are not there is left out.
fn shape_of(model: &CityModel<'_>, object: &Object<'_>, corners: &[u8], (least, numbers): (f32, &mut Numbers)) -> Shape
{
    let mut whole = Shape::default();
    for piece in model.pieces(object)
    {
        let Some((surface, strip)) = surface_of(model, piece).zip(model.raw_strip(object, piece, corners)) else
        {
            continue;
        };
        let before = whole.faces.len();
        numbers.begin_a_piece();
        if add_faces(&mut whole, &strip, (least, numbers)).is_some() && whole.faces.len() > before
        {
            whole.surfaces.push(surface);
        }
        else
        {
            whole.faces.truncate(before);
        }
    }
    whole.light = vec![[u8::MAX; 4]; whole.places.len()];
    return whole;
}

/// Add the triangles of a strip that are not smaller than `least`. `None` when a corner is
/// not there.
fn add_faces(whole: &mut Shape, strip: &RawStrip<'_>, (least, numbers): (f32, &mut Numbers)) -> Option<()>
{
    let surface = u32::try_from(whole.surfaces.len()).ok()?;
    let mut before: [Option<(u16, [f32; 3])>; 2] = [None; 2];
    for number in strip.numbers()
    {
        let last = (number, strip.place(number)?);
        // Two strips are joined by triangles without any ground.
        if let [Some(first), Some(second)] = before
            && first.0 != second.0 && second.0 != last.0 && first.0 != last.0
            && !is_smaller([first.1, second.1, last.1], least)
        {
            let mut corner_of = |(corner, place): (u16, [f32; 3])| {
                return numbers.number_of(corner, || {
                    let own = u32::try_from(whole.places.len()).ok()?;
                    whole.places.push(as_seen(strip.in_the_world(place)));
                    whole.on_texture.push(strip.on_texture(corner));
                    return Some(own);
                });
            };
            let corners = [corner_of(first)?, corner_of(second)?, corner_of(last)?];
            whole.faces.push(Face { corners, surface });
        }
        before = [before[1], Some(last)];
    }
    return Some(());
}

/// Whether the box around a triangle is smaller from corner to corner than `least`.
fn is_smaller([[a, b, c], [d, e, f], [g, h, i]]: [[f32; 3]; 3], least: f32) -> bool
{
    if least <= 0.0
    {
        return false;
    }
    let long = |one: f32, two: f32, three: f32| return one.max(two).max(three) - one.min(two).min(three);
    let (across, up, along) = (long(a, d, g), long(b, e, h), long(c, f, i));
    return across * across + up * up + along * along < least * least;
}

/// The textures of the first of these parts of the city, and of the ones after it as long as
/// they are not too much to hand over at once.
///
/// # Errors
///
/// When there is no such part, or a file is not in the form that is known. A texture that no
/// package has is left out.
pub fn city_textures<S: FileSource>(source: &S, names: &[String]) -> Result<Vec<Vec<PackedTexture>>, String>
{
    let city = City::find(source)?;
    let mut shared = SharedTextures::default();
    let (mut parts, mut bytes) = (Vec::new(), 0_usize);
    for number in names
    {
        let textures = part_textures(&city, number, &mut shared)?;
        bytes = textures.iter().flat_map(|texture| return &texture.sizes).fold(bytes, |sum, size| return sum.saturating_add(size.len()));
        parts.push(textures);
        if bytes >= MOST_BYTES / 2
        {
            break;
        }
    }
    return Ok(parts);
}

fn part_textures<S: FileSource>(city: &City<'_, S>, number: &str, shared: &mut SharedTextures) -> Result<Vec<PackedTexture>, String>
{
    let file = city.read(number, MODEL_FILE)?;
    let model = model_of(number, &file)?;
    let seen = model.objects.iter().filter(|object| return is_seen(object)).flat_map(|object| return model.pieces(object));
    let mut wanted: BTreeSet<String> = seen.filter_map(|piece| return Some(surface_of(&model, piece)?.texture)).filter(|name| return !name.is_empty()).collect();
    let mut textures = Vec::new();
    if let (Ok(header), Ok(pixels)) = (city.read(number, HEADER_FILE), city.read(number, PIXEL_FILE))
    {
        take(&mut wanted, &header, &pixels, &mut textures);
    }
    if !wanted.is_empty()
    {
        for (header, pixels) in shared.read(city)
        {
            take(&mut wanted, header, pixels, &mut textures);
        }
    }
    return Ok(textures);
}

/// Take what is wanted out of a pack.
fn take(wanted: &mut BTreeSet<String>, header: &[u8], pixels: &[u8], textures: &mut Vec<PackedTexture>)
{
    for own in packed_textures(header, pixels).unwrap_or_default()
    {
        let stem = own.name.to_ascii_lowercase();
        let names = [(format!("{OPEN}{stem}"), Holes::Some), (format!("{SOLID}{stem}"), Holes::None), (stem, Holes::AsItsFormat)];
        for (name, holes) in names
        {
            if wanted.contains(&name)
                && let Some(texture) = own.in_sizes(&name, LONGEST_SIDE, holes)
            {
                wanted.remove(&name);
                textures.push(texture);
            }
        }
    }
}

/// The packs that all parts share, header and pixels, read when the first texture of them is
/// asked for.
#[derive(Default)]
struct SharedTextures(Option<Vec<(Vec<u8>, Vec<u8>)>>);

impl SharedTextures
{
    fn read<S: FileSource>(&mut self, city: &City<'_, S>) -> &[(Vec<u8>, Vec<u8>)]
    {
        return self.0.get_or_insert_with(|| {
            let read = |stem: &str, ending: &str| return city.files.read(&format!("{stem}.{ending}")).ok();
            return SHARED.iter().filter_map(|stem| return Some((read(stem, HEADER_FILE)?, read(stem, PIXEL_FILE)?))).collect();
        });
    }
}

/// The name of a texture as it is looked for: files name it with one ending or another.
fn stem_of(name: &str) -> String
{
    let lower = name.to_ascii_lowercase();
    return lower.rsplit_once('.').map(|(stem, _)| return stem.to_string()).unwrap_or(lower);
}
