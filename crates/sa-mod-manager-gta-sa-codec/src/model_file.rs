//! A RenderWare model (`.dff`): the shapes in it with the light on their corners. The
//! layout is in `docs/formats/gta-sa-world.md`.

use sa_mod_manager_world_scene::{Face, Shape, Surface};

use crate::{read_u16, read_u32};

const STRUCT: u32 = 0x01;
const STRING: u32 = 0x02;
const EXTENSION: u32 = 0x03;
const TEXTURE: u32 = 0x06;
const MATERIAL: u32 = 0x07;
const MATERIAL_LIST: u32 = 0x08;
const FRAME_LIST: u32 = 0x0E;
const GEOMETRY: u32 = 0x0F;
const CLUMP: u32 = 0x10;
const ATOMIC: u32 = 0x14;
const GEOMETRY_LIST: u32 = 0x1A;
/// Rockstar's own section with the name of a part.
const PART_NAME: u32 = 0x0253_F2FE;

const HEADER_BYTES: usize = 12;
/// What the format says of a shape.
const HAS_LIGHT: u32 = 0x08;
const HAS_TWO_TEXTURES: u32 = 0x80;
const HAS_TEXTURE: u32 = 0x04;
const IS_NATIVE: u32 = 0x0100_0000;
/// Models of versions before this one say three more numbers of a shape.
const PLAIN_SHAPES_SINCE: u32 = 0x3_4000;
const FACE_BYTES: usize = 8;
const PLACE_BYTES: usize = 12;
const ON_TEXTURE_BYTES: usize = 8;
const LIGHT_BYTES: usize = 4;
const SPHERE_BYTES: usize = 16;
const NUMBER_BYTES: usize = 4;

/// What a part is called that only shows once the thing is broken.
const BROKEN: &str = "_dam";

/// A section: what is in it, and the version of the file.
#[derive(Clone, Copy)]
struct Section<'a>
{
    kind: u32,
    version: u32,
    body: &'a [u8],
}

/// The sections that follow each other in `bytes`. It ends where one is cut short.
fn sections(bytes: &[u8]) -> impl Iterator<Item = Section<'_>>
{
    let mut rest = bytes;
    return std::iter::from_fn(move || {
        let (kind, length) = (read_u32(rest, 0)?, usize::try_from(read_u32(rest, 4)?).ok()?);
        let version = version_of(read_u32(rest, 8)?);
        let (body, after) = rest.get(HEADER_BYTES..)?.split_at_checked(length)?;
        rest = after;
        return Some(Section { kind, version, body });
    });
}

fn first(bytes: &[u8], kind: u32) -> Option<Section<'_>>
{
    return sections(bytes).find(|section| return section.kind == kind);
}

/// The version out of the stamp of a section, as in 0x36003.
fn version_of(stamp: u32) -> u32
{
    if stamp & 0xFFFF_0000 == 0
    {
        return stamp << 8;
    }
    return ((stamp >> 14 & 0x3_FF00).saturating_add(0x3_0000)) | (stamp >> 16 & 0x3F);
}

/// The shape of a model as it stands in the world unbroken. `None` when the bytes are no
/// model.
pub(crate) fn shape(bytes: &[u8]) -> Option<Shape>
{
    let clump = first(bytes, CLUMP)?.body;
    let names = part_names(clump);
    let geometries: Vec<Section<'_>> = sections(first(clump, GEOMETRY_LIST)?.body).filter(|section| return section.kind == GEOMETRY).collect();
    let mut whole = Shape::default();
    for atomic in sections(clump).filter(|section| return section.kind == ATOMIC)
    {
        let of = first(atomic.body, STRUCT)?.body;
        let (part, geometry) = (usize::try_from(read_u32(of, 0)?).ok()?, usize::try_from(read_u32(of, 4)?).ok()?);
        if names.get(part).is_some_and(|name| return name.to_ascii_lowercase().contains(BROKEN))
        {
            continue;
        }
        if let Some(shape) = geometries.get(geometry).and_then(|section| return geometry_shape(*section))
        {
            whole.add(shape);
        }
    }
    return Some(whole);
}

/// The names of a model's parts, in the order of the parts.
fn part_names(clump: &[u8]) -> Vec<String>
{
    let Some(list) = first(clump, FRAME_LIST) else
    {
        return Vec::new();
    };
    let extensions = sections(list.body).filter(|section| return section.kind == EXTENSION);
    let names = extensions.map(|extension| return first(extension.body, PART_NAME).map_or_else(String::new, |name| return text(name.body)));
    return names.collect();
}

/// The text up to the first zero.
fn text(bytes: &[u8]) -> String
{
    return String::from_utf8_lossy(bytes.split(|byte| return *byte == 0).next().unwrap_or(&[])).into_owned();
}

/// Where the parts of a geometry's structure lie.
struct Layout
{
    corners: usize,
    faces: usize,
    light: Option<usize>,
    on_texture: Option<usize>,
    face_start: usize,
    sphere: usize,
}

impl Layout
{
    /// Out of the first bytes of the structure, which need not be all there.
    fn read(of: &[u8], version: u32) -> Option<Self>
    {
        let format = read_u32(of, 0)?;
        if format & IS_NATIVE != 0
        {
            return None;
        }
        let count = |offset: usize| return usize::try_from(read_u32(of, offset)?).ok();
        let (faces, corners) = (count(4)?, count(8)?);
        let stated = usize::try_from(format >> 16 & 0xFF).ok()?;
        let textures = match stated
        {
            0 if format & HAS_TWO_TEXTURES != 0 => 2,
            0 if format & HAS_TEXTURE != 0 => 1,
            stated => stated,
        };
        let mut next = if version < PLAIN_SHAPES_SINCE { 28_usize } else { 16 };
        let mut take = |length: usize| {
            let start = next;
            next = next.checked_add(length)?;
            return Some(start);
        };
        let light = if format & HAS_LIGHT == 0 { None } else { Some(take(corners.checked_mul(LIGHT_BYTES)?)?) };
        let on_texture = if textures == 0 { None } else { Some(take(corners.checked_mul(ON_TEXTURE_BYTES)?.checked_mul(textures)?)?) };
        let face_start = take(faces.checked_mul(FACE_BYTES)?)?;
        return Some(Self { corners, faces, light, on_texture, face_start, sphere: next });
    }
}

fn floats<const N: usize>(bytes: &[u8]) -> Option<[f32; N]>
{
    let mut floats = [0.0; N];
    for (float, own) in floats.iter_mut().zip(bytes.as_chunks::<NUMBER_BYTES>().0)
    {
        *float = f32::from_le_bytes(*own);
    }
    return floats.iter().all(|float| return float.is_finite()).then_some(floats);
}

fn geometry_shape(geometry: Section<'_>) -> Option<Shape>
{
    let of = first(geometry.body, STRUCT)?.body;
    let layout = Layout::read(of, geometry.version)?;
    let list = |start: usize, each: usize, count: usize| return of.get(start..start.checked_add(count.checked_mul(each)?)?);
    // The ball around it, then two numbers that say which lists follow.
    let place_start = layout.sphere.checked_add(SPHERE_BYTES)?.checked_add(2 * NUMBER_BYTES)?;
    let places = list(place_start, PLACE_BYTES, layout.corners)?.chunks_exact(PLACE_BYTES).map(floats).collect::<Option<Vec<[f32; 3]>>>()?;
    let on_texture = match layout.on_texture
    {
        Some(start) => list(start, ON_TEXTURE_BYTES, layout.corners)?.chunks_exact(ON_TEXTURE_BYTES).map(|place| return floats(place).unwrap_or_default()).collect(),
        None => vec![[0.0; 2]; layout.corners],
    };
    let light = match layout.light
    {
        Some(start) => list(start, LIGHT_BYTES, layout.corners)?.as_chunks::<LIGHT_BYTES>().0.to_vec(),
        None => vec![[u8::MAX; 4]; layout.corners],
    };
    let surfaces = surfaces(first(geometry.body, MATERIAL_LIST)?.body)?;
    let corners = u32::try_from(places.len()).ok()?;
    let count = u32::try_from(surfaces.len()).ok()?;
    let faces = list(layout.face_start, FACE_BYTES, layout.faces)?.chunks_exact(FACE_BYTES).filter_map(|face| {
        let number = |offset: usize| return read_u16(face, offset).map(u32::from);
        let face = Face { corners: [number(2)?, number(0)?, number(6)?], surface: number(4)? };
        return (face.surface < count && face.corners.iter().all(|corner| return *corner < corners)).then_some(face);
    });
    return Some(Shape { places, on_texture, light, faces: faces.collect(), surfaces, textures: Vec::new() });
}

fn surfaces(list: &[u8]) -> Option<Vec<Surface>>
{
    let numbers = first(list, STRUCT)?.body;
    let mut own = sections(list).filter(|section| return section.kind == MATERIAL);
    let mut surfaces: Vec<Surface> = Vec::new();
    for number in numbers.as_chunks::<NUMBER_BYTES>().0.iter().skip(1)
    {
        // One that was there before is named by its number instead of being repeated.
        let surface = match usize::try_from(i32::from_le_bytes(*number))
        {
            Ok(before) => surfaces.get(before).cloned(),
            Err(_) => own.next().and_then(|material| return surface(material.body)),
        };
        surfaces.push(surface.unwrap_or(Surface { color: [u8::MAX; 4], ..Surface::default() }));
    }
    return Some(surfaces);
}

fn surface(material: &[u8]) -> Option<Surface>
{
    let color = *first(material, STRUCT)?.body.get(4..)?.first_chunk()?;
    let texture = first(material, TEXTURE).and_then(|texture| return first(texture.body, STRING)).map_or_else(String::new, |name| return text(name.body));
    return Some(Surface { texture: texture.to_ascii_lowercase(), color, is_solid: false });
}

/// The ball around a model: its middle and its reach. `read` gives parts of the file, so
/// that not all of it has to be read for this.
pub(crate) fn ball(length: usize, read: impl Fn(usize, usize) -> Option<Vec<u8>>) -> Option<([f32; 3], f32)>
{
    const FRONT_BYTES: usize = 2048;
    let front = read(0, FRONT_BYTES.min(length))?;
    // Textures that move are described before the model itself.
    let clump = skip_to(&front, 0, CLUMP)?.checked_add(HEADER_BYTES)?;
    let frames = skip_to(&front, clump, FRAME_LIST)?;
    let list = skip_to(&front, frames, GEOMETRY_LIST)?;
    // The list says its count first, then the first geometry begins with its structure.
    let geometry = skip_to(&front, list.checked_add(HEADER_BYTES)?, GEOMETRY)?;
    let own = geometry.checked_add(HEADER_BYTES)?;
    let version = version_of(read_u32(&front, own.checked_add(8)?)?);
    let of = own.checked_add(HEADER_BYTES)?;
    let sphere = of.checked_add(Layout::read(front.get(of..)?, version)?.sphere)?;
    let [x, y, z, reach] = floats(&read(sphere, SPHERE_BYTES)?)?;
    return Some(([x, y, z], reach));
}

/// Where the first section of this kind begins, at or after the one at `start`.
fn skip_to(bytes: &[u8], start: usize, kind: u32) -> Option<usize>
{
    let mut at = start;
    while read_u32(bytes, at)? != kind
    {
        let length = usize::try_from(read_u32(bytes, at.checked_add(4)?)?).ok()?;
        at = at.checked_add(HEADER_BYTES)?.checked_add(length)?;
    }
    return Some(at);
}

#[cfg(test)]
mod tests;
