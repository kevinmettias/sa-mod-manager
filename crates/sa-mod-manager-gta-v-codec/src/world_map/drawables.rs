//! Drawables of GTA V Enhanced's world (`.ydr`, type 0x4068c7f0), unpacked: their name and
//! the corners and triangles of their geometries. The layout is in `docs/formats/gta-v-save.md`,
//! "A drawable of the Enhanced edition" and "A corner and a triangle of the Enhanced edition".

use miniz_oxide::inflate::decompress_to_vec_with_limit;

use super::resource::{RESOURCE_HEADER, inflate_prefix, system_offset};
use crate::read_u32_le;

/// The first number of an unpacked drawable of the Enhanced edition, and of a drawable
/// dictionary that holds several of them.
const DRAWABLE: u32 = 0x4068_c7f0;
const DICTIONARY: u32 = 0x4068_e798;
/// Where the drawables inside a dictionary begin to be looked for.
const FIRST_IN_DICTIONARY: usize = 0x10;
/// Where the name is, and where the list of models is.
const NAME_POINTER: usize = 0xa8;
const MODELS_POINTER: usize = 0x50;
/// A list is a pointer to its entries, and the u16 count 8 bytes after that pointer.
const LIST_COUNT: usize = 0x08;
const LIST_ENTRY: usize = 8;
/// Offsets in a model and a geometry.
const MODEL_GEOMETRIES: usize = 0x08;
const GEOMETRY_INDEX_BUFFER: usize = 0x38;
const GEOMETRY_INDEX_COUNT: usize = 0x58;
const GEOMETRY_CORNER_COUNT: usize = 0x60;
const GEOMETRY_STRIDE: usize = 0x70;
const GEOMETRY_CORNER_DATA: usize = 0x78;
/// Offsets in an index buffer: where its u16 indices begin, the newer game first, then the older.
const INDEX_DATA: [usize; 2] = [0x18, 0x10];
/// A corner of the Enhanced edition is 36 bytes: place at 0, normal at 12, texture coordinates
/// at 28, and 4 packed bytes at 24 that are not read yet.
const CORNER_BYTES: usize = 36;
const CORNER_PLACE: usize = 0;
const CORNER_NORMAL: usize = 12;
const CORNER_TEXTURE: usize = 28;
/// How many models and geometries one drawable may hold, and corners and indices one geometry.
const MOST_MODELS: usize = 64;
const MOST_GEOMETRIES: usize = 256;
const MOST_CORNERS: usize = 1_000_000;
const MOST_INDICES: usize = 3_000_000;

/// One corner of a geometry in the model's own metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawableCorner
{
    pub place: [f32; 3],
    pub normal: [f32; 3],
    pub texture: [f32; 2],
}

/// One geometry of a model: its corners, and the corners of each triangle in order.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawableMesh
{
    pub corners: Vec<DrawableCorner>,
    pub triangles: Vec<[u16; 3]>,
    /// The texture names the material this geometry draws with points at, in slot order.
    pub textures: Vec<String>,
    /// The texture its material names as its diffuse (albedo) sheet, if it names one.
    pub diffuse: Option<String>,
}

/// A drawable that was read: its name without the `.#dr` ending, which the model's hash is over,
/// its geometries in order, and the texture names its shaders point at.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawable
{
    pub name: String,
    pub meshes: Vec<DrawableMesh>,
    pub textures: Vec<String>,
}

/// The tag of a texture reference inside a drawable, which holds the pointer to its name.
const TEXTURE_OBJECT: u32 = 0x406b_7940;
const TEXTURE_OBJECT_NAME: usize = 0x28;
const MOST_NAME: usize = 64;
/// The shader group of a drawable, the pointer to its material list and the count of materials.
const SHADER: u32 = 0x406b_b978;
const SHADER_MATERIALS: usize = 0x10;
const SHADER_MATERIAL_COUNT: usize = 0x18;
/// A material (a shader effect with the preset `meta`) and where its texture table, its
/// parameter table and a model's list of material numbers sit.
const SHADER_PRESET_META: u32 = 0x6d65_7461;
const MATERIAL_TEXTURES: usize = 0x10;
const MATERIAL_PARAMS: usize = 0x20;
const MODEL_SHADER_MAPPING: usize = 0x20;
/// The bytes before the parameters in a parameter table: how many buffers, textures and so on.
const PARAM_INFOS_HEADER: usize = 8;
const MOST_MATERIALS: usize = 64;
const MOST_PARAMS: usize = 64;
const MOST_TEXTURES_IN_MATERIAL: usize = 32;
/// The parameter names of the diffuse (albedo) sheet of a material in the newer format.
const DIFFUSE_PARAMS: [u32; 5] = [3_370_697_346, 756_347_250, 3_464_205_966, 934_209_648, 1_220_611_861];

/// The texture names a drawable's texture references point at, between `from` and the next
/// drawable in the same dictionary. A name is plain text of 1 to 64 printable bytes; the
/// drawable's own name and its `.#dr` ending are left out, and a name seen twice is kept once.
fn texture_names_in(bytes: &[u8], from: usize, own: &str) -> Vec<String>
{
    let mut names: Vec<String> = Vec::new();
    let full = format!("{own}.#dr");
    let mut at = from;
    let end = next_drawable_in(bytes, from).unwrap_or(bytes.len());
    while at.saturating_add(4) <= end
    {
        if read_u32_le(bytes, at) == Some(TEXTURE_OBJECT)
            && let Some(pointer_at) = at.checked_add(TEXTURE_OBJECT_NAME)
            && let Some(name_at) = system_offset(bytes, pointer_at)
            && let Some(raw) = bytes.get(name_at..)
        {
            let length = raw.iter().position(|byte| return *byte == 0).unwrap_or(raw.len()).min(MOST_NAME);
            let Some(text) = raw.get(..length) else
            {
                at = at.saturating_add(4);
                continue;
            };
            if !text.is_empty()
                && text.iter().all(|byte| return (0x21..=0x7e).contains(byte))
            {
                let name = String::from_utf8_lossy(text).to_string();
                if !name.eq_ignore_ascii_case(own) && !name.eq_ignore_ascii_case(&full) && !names.contains(&name)
                {
                    names.push(name);
                }
            }
        }
        at = at.saturating_add(4);
    }
    return names;
}

/// Where the next drawable of the same dictionary begins after `from`, if one does.
fn next_drawable_in(bytes: &[u8], from: usize) -> Option<usize>
{
    let mut at = from.checked_add(4)?;
    while at.saturating_add(8) <= bytes.len()
    {
        if read_u32_le(bytes, at) == Some(DRAWABLE) && read_u32_le(bytes, at.saturating_add(4)) == Some(1)
        {
            return Some(at);
        }
        at = at.saturating_add(4);
    }
    return None;
}

/// The name of the texture a `0x406b7940` texture reference at `object` stands for.
fn texture_object_name(bytes: &[u8], object: usize) -> Option<String>
{
    if read_u32_le(bytes, object)? != TEXTURE_OBJECT
    {
        return None;
    }
    let name_at = system_offset(bytes, object.checked_add(TEXTURE_OBJECT_NAME)?)?;
    let raw = bytes.get(name_at..)?;
    let length = raw.iter().position(|byte| return *byte == 0).unwrap_or(raw.len()).min(MOST_NAME);
    let text = raw.get(..length)?;
    if text.is_empty() || !text.iter().all(|byte| return (0x21..=0x7e).contains(byte))
    {
        return None;
    }
    return Some(String::from_utf8_lossy(text).to_string());
}

/// The textures of one material of a drawable: the names its texture parameters point at, and
/// which of them is its diffuse sheet. The material is a shader effect with the preset `meta`:
/// its texture table is at +0x10 and its parameter table at +0x20; the texture count and the
/// parameter count head the parameter table, then pairs of parameter name and data, where a
/// data word whose lowest two bits are zero names a texture by index.
fn material_textures(bytes: &[u8], entry: usize) -> (Option<String>, Vec<String>)
{
    let mut names: Vec<String> = Vec::new();
    let mut diffuse: Option<String> = None;
    if entry.checked_add(4).and_then(|field| return read_u32_le(bytes, field)) != Some(SHADER_PRESET_META)
    {
        return (diffuse, names);
    }
    let (Some(table), Some(infos)) = (
        entry.checked_add(MATERIAL_TEXTURES).and_then(|field| return system_offset(bytes, field)),
        entry.checked_add(MATERIAL_PARAMS).and_then(|field| return system_offset(bytes, field)),
    ) else
    {
        return (diffuse, names);
    };
    let (Some(texture_count), Some(parameter_count)) = (bytes.get(infos.saturating_add(1)).copied(), bytes.get(infos.saturating_add(4)).copied()) else
    {
        return (diffuse, names);
    };
    let texture_count = usize::from(texture_count).min(MOST_TEXTURES_IN_MATERIAL);
    for number in 0..usize::from(parameter_count).min(MOST_PARAMS)
    {
        let Some(at) = number.checked_mul(8).and_then(|offset| return infos.checked_add(PARAM_INFOS_HEADER)?.checked_add(offset)) else
        {
            break;
        };
        let (Some(hash), Some(data)) = (read_u32_le(bytes, at), read_u32_le(bytes, at.saturating_add(4))) else
        {
            break;
        };
        if data & 0x3 != 0
        {
            continue;
        }
        let index = usize::try_from((data >> 2) & 0xff).unwrap_or(usize::MAX);
        if index >= texture_count
        {
            continue;
        }
        let object = index.checked_mul(8).and_then(|offset| return table.checked_add(offset)).and_then(|word| return system_offset(bytes, word));
        let Some(name) = object.and_then(|object| return texture_object_name(bytes, object)) else
        {
            continue;
        };
        if DIFFUSE_PARAMS.contains(&hash) && diffuse.is_none()
        {
            diffuse = Some(name.clone());
        }
        if !names.contains(&name)
        {
            names.push(name);
        }
    }
    return (diffuse, names);
}

/// The materials of the shader group whose tag lies in `from..to`, each a diffuse sheet name
/// and its texture names. A model numbers the material of each geometry in its shader mapping.
fn materials_in(bytes: &[u8], from: usize, to: usize) -> Vec<(Option<String>, Vec<String>)>
{
    let mut shader = None;
    let mut at = from;
    while at.saturating_add(4) <= to
    {
        if read_u32_le(bytes, at) == Some(SHADER)
        {
            shader = Some(at);
            break;
        }
        at = at.saturating_add(4);
    }
    let Some(shader) = shader else
    {
        return Vec::new();
    };
    let (Some(list_at), Some(count_at)) = (shader.checked_add(SHADER_MATERIALS), shader.checked_add(SHADER_MATERIAL_COUNT)) else
    {
        return Vec::new();
    };
    let Some(list) = system_offset(bytes, list_at) else
    {
        return Vec::new();
    };
    let Some(count) = read_u32_le(bytes, count_at).and_then(|word| return usize::try_from(word & 0xffff).ok()) else
    {
        return Vec::new();
    };
    let mut all = Vec::new();
    for index in 0..count.min(MOST_MATERIALS)
    {
        let entry = index.checked_mul(8).and_then(|offset| return list.checked_add(offset)).and_then(|word| return system_offset(bytes, word));
        all.push(entry.map_or_else(|| return (None, Vec::new()), |entry| return material_textures(bytes, entry)));
    }
    return all;
}

/// Read one unpacked drawable that begins at the start of `bytes`. Anything that does not read
/// as one gives `None`; a geometry that does not read is left out, and the rest is given.
#[must_use]
pub fn read_drawable(bytes: &[u8]) -> Option<Drawable>
{
    return read_drawable_at(bytes, 0);
}

/// The same for a drawable that begins at `at` in `bytes`, such as one inside a drawable
/// dictionary. Its name loses its `.#dr` or `.#dd` ending, which the model's hash is over.
#[must_use]
pub fn read_drawable_at(bytes: &[u8], at: usize) -> Option<Drawable>
{
    if read_u32_le(bytes, at)? != DRAWABLE
    {
        return None;
    }
    let name_at = system_offset(bytes, at.checked_add(NAME_POINTER)?)?;
    let raw = bytes.get(name_at..)?.split(|byte| return *byte == 0).next()?;
    let full = String::from_utf8_lossy(raw).to_string();
    let name = full.strip_suffix(".#dr").or_else(|| return full.strip_suffix(".#dd")).map_or(full.clone(), str::to_string);
    let mut numbered: Vec<(DrawableMesh, usize)> = Vec::new();
    for model in behind_a_header(bytes, at.checked_add(MODELS_POINTER)?, MOST_MODELS)
    {
        let Some(list_at) = model.checked_add(MODEL_GEOMETRIES) else
        {
            continue;
        };
        let mapping = model.checked_add(MODEL_SHADER_MAPPING).and_then(|field| return system_offset(bytes, field));
        for (number, geometry) in directly(bytes, list_at, MOST_GEOMETRIES).into_iter().enumerate()
        {
            if let Some(mesh) = geometry_at(bytes, geometry)
            {
                let material = mapping
                    .and_then(|mapping| return number.checked_mul(2)?.checked_add(mapping))
                    .and_then(|cell| return read_u16_le_at(bytes, cell))
                    .map_or(0, usize::from);
                numbered.push((mesh, material));
            }
        }
    }
    let end = next_drawable_in(bytes, at).unwrap_or(bytes.len());
    let materials = materials_in(bytes, at, end);
    let mut meshes = Vec::with_capacity(numbered.len());
    for (mut mesh, material) in numbered
    {
        if let Some((diffuse, names)) = materials.get(material)
        {
            mesh.diffuse = diffuse.clone();
            mesh.textures = names.clone();
        }
        meshes.push(mesh);
    }
    let mut textures = Vec::new();
    for mesh in &meshes
    {
        for texture in mesh.diffuse.iter().chain(&mesh.textures)
        {
            if !texture.eq_ignore_ascii_case(&name) && !texture.eq_ignore_ascii_case(&full) && !textures.contains(texture)
            {
                textures.push(texture.clone());
            }
        }
    }
    if textures.is_empty()
    {
        textures = texture_names_in(bytes, at, &name);
    }
    return Some(Drawable { name, meshes, textures });
}

/// The drawables inside one unpacked drawable dictionary (type 0x4068e798). Each embedded
/// drawable carries its own type word and version word like a standalone one.
#[must_use]
pub fn read_dictionary_drawables(bytes: &[u8]) -> Vec<Drawable>
{
    return read_dictionary_drawable_places(bytes).into_iter().map(|(_, drawable)| return drawable).collect();
}

/// The same drawables of a dictionary, each with the offset in its unpacked bytes where it
/// begins, which a place of the world can name it by.
#[must_use]
pub fn read_dictionary_drawable_places(bytes: &[u8]) -> Vec<(usize, Drawable)>
{
    let mut found = Vec::new();
    if read_u32_le(bytes, 0) != Some(DICTIONARY)
    {
        return found;
    }
    let mut at = FIRST_IN_DICTIONARY;
    while at.saturating_add(8) <= bytes.len()
    {
        if read_u32_le(bytes, at) == Some(DRAWABLE) && read_u32_le(bytes, at.saturating_add(4)) == Some(1)
            && let Some(drawable) = read_drawable_at(bytes, at)
        {
            found.push((at, drawable));
            at = at.saturating_add(8);
            continue;
        }
        at = at.saturating_add(4);
    }
    return found;
}

/// A drawable found in an archive: the offset of its resource on a 512-byte block, where in
/// the unpacked resource it begins, and the drawable itself.
#[derive(Clone, Debug)]
pub struct DrawablePlace
{
    pub block: u64,
    pub inner: usize,
    pub drawable: Drawable,
}

/// The same scan as [`read_archive_drawables`], which also gives where each wanted drawable
/// lies so that it can be read again on its own by [`drawable_in_resource`].
#[must_use]
pub fn read_archive_drawable_places(archive_size: u64, read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>, wanted: &mut dyn FnMut(&str) -> bool) -> Vec<DrawablePlace>
{
    let mut found = Vec::new();
    let mut base = 0u64;
    while base < archive_size
    {
        let Some(chunk) = read(base, CHUNK + 1024) else
        {
            break;
        };
        let mut at = 0usize;
        while at.saturating_add(512) <= chunk.len().min(CHUNK)
        {
            let head = chunk.get(at.saturating_add(RESOURCE_HEADER)..at.saturating_add(512)).map_or_else(Vec::new, |raw| return inflate_prefix(raw, 0x20));
            let kind = read_u32_le(&head, 0);
            let block = base.saturating_add(at as u64);
            if matches!(kind, Some(DRAWABLE | DICTIONARY)) && read_u32_le(&head, 4) == Some(1)
                && let Some(packed) = read(block.saturating_add(RESOURCE_HEADER as u64), MOST_PACKED)
                && let Ok(bytes) = decompress_to_vec_with_limit(&packed, MOST_INFLATED)
            {
                let places: Vec<(usize, Drawable)> = if kind == Some(DICTIONARY)
                {
                    read_dictionary_drawable_places(&bytes)
                }
                else
                {
                    read_drawable(&bytes).map(|drawable| return vec![(0usize, drawable)]).unwrap_or_default()
                };
                found.extend(places.into_iter().filter(|(_, drawable)| return wanted(&drawable.name)).map(|(inner, drawable)| return DrawablePlace { block, inner, drawable }));
            }
            at = at.saturating_add(512);
        }
        base = base.saturating_add(CHUNK as u64);
    }
    return found;
}

/// Read again the one drawable that lies at `inner` in the resource on the 512-byte `block` of
/// an archive, as [`read_archive_drawable_places`] gives it.
#[must_use]
pub fn drawable_in_resource(archive_size: u64, read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>, block: u64, inner: usize) -> Option<Drawable>
{
    if block >= archive_size
    {
        return None;
    }
    let packed = read(block.checked_add(RESOURCE_HEADER as u64)?, MOST_PACKED)?;
    let bytes = decompress_to_vec_with_limit(&packed, MOST_INFLATED).ok()?;
    return read_drawable_at(&bytes, inner);
}

/// How much of an archive is looked at in one go, a multiple of 512 bytes, and how much of
/// one drawable is read.
const CHUNK: usize = 4 * 1024 * 1024;
const MOST_PACKED: usize = 8 * 1024 * 1024;
const MOST_INFLATED: usize = 8 * 1024 * 1024;

/// Read from one archive every drawable whose name `wanted` lets through, standalone or inside
/// a drawable dictionary. The archive is scanned block by block as for the textures: the index
/// is not needed, and a stream of any deflate kind is taken.
#[must_use]
pub fn read_archive_drawables(archive_size: u64, read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>, wanted: &mut dyn FnMut(&str) -> bool) -> Vec<Drawable>
{
    let mut found = Vec::new();
    let mut base = 0u64;
    while base < archive_size
    {
        let Some(chunk) = read(base, CHUNK + 1024) else
        {
            break;
        };
        let mut at = 0usize;
        while at.saturating_add(512) <= chunk.len().min(CHUNK)
        {
            let head = chunk.get(at.saturating_add(RESOURCE_HEADER)..at.saturating_add(512)).map_or_else(Vec::new, |raw| return inflate_prefix(raw, 0x20));
            let kind = read_u32_le(&head, 0);
            if matches!(kind, Some(DRAWABLE | DICTIONARY)) && read_u32_le(&head, 4) == Some(1)
                && let Some(packed) = read(base.saturating_add(at as u64).saturating_add(RESOURCE_HEADER as u64), MOST_PACKED)
                && let Ok(bytes) = decompress_to_vec_with_limit(&packed, MOST_INFLATED)
            {
                let drawables = if kind == Some(DICTIONARY)
                {
                    read_dictionary_drawables(&bytes)
                }
                else
                {
                    read_drawable(&bytes).into_iter().collect()
                };
                found.extend(drawables.into_iter().filter(|drawable| return wanted(&drawable.name)));
            }
            at = at.saturating_add(512);
        }
        base = base.saturating_add(CHUNK as u64);
    }
    return found;
}

/// What a list of the drawable leads to, when its pointer at `at` leads to a small header
/// whose own first pointer leads to the entries and which keeps the u16 count 8 bytes on: the
/// list of models.
fn behind_a_header(bytes: &[u8], at: usize, most: usize) -> Vec<usize>
{
    let Some(header) = system_offset(bytes, at) else
    {
        return Vec::new();
    };
    let count = count_at(bytes, header, most);
    let Some(entries) = system_offset(bytes, header) else
    {
        return Vec::new();
    };
    return (0..count).filter_map(|number| return system_offset(bytes, entries.checked_add(number.checked_mul(LIST_ENTRY)?)?)).collect();
}

/// What a list leads to whose pointer at `at` leads straight to its entries, the u16 count 8
/// bytes after that pointer: the geometries of a model.
fn directly(bytes: &[u8], at: usize, most: usize) -> Vec<usize>
{
    let Some(entries) = system_offset(bytes, at) else
    {
        return Vec::new();
    };
    let count = count_at(bytes, at, most);
    return (0..count).filter_map(|number| return system_offset(bytes, entries.checked_add(number.checked_mul(LIST_ENTRY)?)?)).collect();
}

fn count_at(bytes: &[u8], at: usize, most: usize) -> usize
{
    return bytes
        .get(at.checked_add(LIST_COUNT).unwrap_or(usize::MAX)..)
        .and_then(|rest| return rest.first_chunk::<2>())
        .map_or(0usize, |two| return usize::from(u16::from_le_bytes(*two)))
        .min(most);
}

fn geometry_at(bytes: &[u8], at: usize) -> Option<DrawableMesh>
{
    let index_count = usize::try_from(read_u32_le(bytes, at.checked_add(GEOMETRY_INDEX_COUNT)?)?).ok()?;
    let corner_count = usize::from(read_u16_le_at(bytes, at.checked_add(GEOMETRY_CORNER_COUNT)?)?);
    let stride = usize::from(read_u16_le_at(bytes, at.checked_add(GEOMETRY_STRIDE)?)?);
    if stride != CORNER_BYTES || corner_count > MOST_CORNERS || index_count > MOST_INDICES || index_count % 3 != 0
    {
        return None;
    }
    let data_at = at.checked_add(GEOMETRY_CORNER_DATA)?;
    let corner_data = system_offset(bytes, data_at)?;
    let corners: Vec<DrawableCorner> = bytes
        .get(corner_data..corner_data.checked_add(corner_count.checked_mul(stride)?)?)?
        .chunks_exact(stride)
        .map(|corner| -> Option<DrawableCorner> {
            return Some(DrawableCorner {
                place: floats(corner, CORNER_PLACE)?,
                normal: floats(corner, CORNER_NORMAL)?,
                texture: [number(corner, CORNER_TEXTURE)?, number(corner, CORNER_TEXTURE + 4)?],
            });
        })
        .collect::<Option<Vec<DrawableCorner>>>()?;
    let buffer = system_offset(bytes, at.checked_add(GEOMETRY_INDEX_BUFFER)?)?;
    let index_data = INDEX_DATA.iter().find_map(|offset| return system_offset(bytes, buffer.checked_add(*offset)?))?;
    let indices = bytes.get(index_data..index_data.checked_add(index_count.checked_mul(2)?)?)?;
    let triangles: Vec<[u16; 3]> = indices
        .chunks_exact(6)
        .filter_map(|triangle| return triangle.chunks_exact(2).map(|part| return Some(u16::from_le_bytes(part.try_into().ok()?))).collect::<Option<Vec<u16>>>())
        .filter_map(|three| return match three.as_slice() { [a, b, c] if [a, b, c].iter().all(|i| return usize::from(**i) < corner_count) => Some([*a, *b, *c]), _ => None })
        .collect();
    return (!corners.is_empty() && !triangles.is_empty()).then_some(DrawableMesh { corners, triangles, textures: Vec::new(), diffuse: None });
}

fn read_u16_le_at(bytes: &[u8], at: usize) -> Option<u16>
{
    return Some(u16::from_le_bytes(*bytes.get(at..at.checked_add(2)?)?.first_chunk::<2>()?));
}

fn number(corner: &[u8], at: usize) -> Option<f32>
{
    return Some(f32::from_le_bytes(*corner.get(at..at.checked_add(4)?)?.first_chunk::<4>()?));
}

fn floats(corner: &[u8], at: usize) -> Option<[f32; 3]>
{
    return Some([number(corner, at)?, number(corner, at.checked_add(4)?)?, number(corner, at.checked_add(8)?)?]);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// A small unpacked drawable of one model with one geometry of one triangle, beginning at
    /// `base` in the bytes it is given.
    fn candidate_at(base: usize) -> Vec<u8>
    {
        let mut bytes = vec![0u8; base + 0x400];
        let put = |bytes: &mut Vec<u8>, at: usize, value: u32| bytes[base + at..base + at + 4].copy_from_slice(&value.to_le_bytes());
        bytes[base..base + 4].copy_from_slice(&DRAWABLE.to_le_bytes());
        bytes[base + 4..base + 8].copy_from_slice(&1_u32.to_le_bytes());
        // Name at 0x300.
        put(&mut bytes, NAME_POINTER, 0x5000_0000 | (base + 0x300) as u32);
        bytes[base + 0x300..base + 0x308].copy_from_slice(b"prop\0\0\0\0");
        // Models list: pointer at 0x50 to a header at 0x60 (count at 0x68, its own pointer at
        // 0x60 to entries at 0x80); one model at 0x100.
        put(&mut bytes, MODELS_POINTER, 0x5000_0000 | (base + 0x60) as u32);
        bytes[base + 0x68..base + 0x6a].copy_from_slice(&1_u16.to_le_bytes());
        put(&mut bytes, 0x60, 0x5000_0000 | (base + 0x80) as u32);
        put(&mut bytes, 0x80, 0x5000_0000 | (base + 0x100) as u32);
        // The model's geometries: pointer at 0x108 straight to entries at 0xc0, count at 0x110;
        // one at 0x180.
        put(&mut bytes, 0x108, 0x5000_0000 | (base + 0xc0) as u32);
        bytes[base + 0x110..base + 0x112].copy_from_slice(&1_u16.to_le_bytes());
        put(&mut bytes, 0xc0, 0x5000_0000 | (base + 0x180) as u32);
        let geo = 0x180;
        put(&mut bytes, geo + GEOMETRY_INDEX_BUFFER, 0x5000_0000 | (base + 0xe0) as u32);
        put(&mut bytes, geo + GEOMETRY_INDEX_COUNT, 3);
        bytes[base + geo + GEOMETRY_CORNER_COUNT..base + geo + GEOMETRY_CORNER_COUNT + 2].copy_from_slice(&3_u16.to_le_bytes());
        bytes[base + geo + GEOMETRY_STRIDE..base + geo + GEOMETRY_STRIDE + 2].copy_from_slice(&36_u16.to_le_bytes());
        put(&mut bytes, geo + GEOMETRY_CORNER_DATA, 0x5000_0000 | (base + 0x200) as u32);
        // The index buffer at 0xe0 points to its indices at 0x280, after the corners.
        put(&mut bytes, 0xf8, 0x5000_0000 | (base + 0x280) as u32);
        for (index, i) in [0_u16, 1, 2].into_iter().enumerate()
        {
            bytes[base + 0x280 + index * 2..base + 0x282 + index * 2].copy_from_slice(&i.to_le_bytes());
        }
        for (corner, place) in [[1.0_f32, 2.0, 3.0], [4.0, 2.0, 3.0], [4.0, 5.0, 3.0]].into_iter().enumerate()
        {
            let at = base + 0x200 + corner * 36;
            for (part, value) in place.iter().enumerate()
            {
                bytes[at + part * 4..at + part * 4 + 4].copy_from_slice(&value.to_le_bytes());
            }
            bytes[at + 20..at + 24].copy_from_slice(&1.0_f32.to_le_bytes());
            bytes[at + 28..at + 32].copy_from_slice(&0.25_f32.to_le_bytes());
            bytes[at + 32..at + 36].copy_from_slice(&0.75_f32.to_le_bytes());
        }
        return bytes;
    }

    #[test]
    fn a_drawable_gives_its_name_corners_and_triangles()
    {
        let found = read_drawable(&candidate_at(0)).expect("it reads");
        assert_eq!(found.name, "prop");
        assert_eq!(found.meshes.len(), 1);
        let mesh = &found.meshes[0];
        assert_eq!(mesh.corners.len(), 3);
        assert_eq!(mesh.corners[1], DrawableCorner { place: [4.0, 2.0, 3.0], normal: [0.0, 0.0, 1.0], texture: [0.25, 0.75] });
        assert_eq!(mesh.triangles, [[0, 1, 2]]);
    }

    #[test]
    fn anything_that_is_no_drawable_gives_none()
    {
        assert!(read_drawable(&[]).is_none());
        assert!(read_drawable(&[0; 0x400]).is_none());
    }

    #[test]
    fn an_archive_is_scanned_for_the_drawables_that_are_wanted()
    {
        // A standalone drawable on the third block, and a dictionary with one drawable inside
        // after it.
        let packed = miniz_oxide::deflate::compress_to_vec(&candidate_at(0), 6);
        let mut dictionary = candidate_at(0x20);
        dictionary[0..4].copy_from_slice(&DICTIONARY.to_le_bytes());
        dictionary[4..8].copy_from_slice(&1_u32.to_le_bytes());
        let packed_dictionary = miniz_oxide::deflate::compress_to_vec(&dictionary, 6);
        let mut archive = vec![0xAAu8; 512 * 2];
        for resource in [&packed[..], &packed_dictionary[..]]
        {
            archive.extend_from_slice(&[0x55; 16]);
            archive.extend_from_slice(resource);
            archive.resize(archive.len().div_ceil(512) * 512, 0);
        }
        let size = archive.len() as u64;
        let mut read = |offset: u64, length: usize| {
            let start = usize::try_from(offset).ok()?;
            let end = start.checked_add(length)?.min(archive.len());
            return archive.get(start..end).map(<[u8]>::to_vec);
        };
        let found = read_archive_drawables(size, &mut read, &mut |name| return name == "prop");
        assert_eq!(found.len(), 2, "one standalone and one inside a dictionary");
        assert!(found.iter().all(|drawable| return drawable.meshes[0].triangles == [[0, 1, 2]]));
        assert!(read_archive_drawables(size, &mut read, &mut |_| return false).is_empty());
    }

    #[test]
    fn the_drawables_of_a_dictionary_are_read_too()
    {
        let mut bytes = candidate_at(0x20);
        bytes[0..4].copy_from_slice(&DICTIONARY.to_le_bytes());
        bytes[4..8].copy_from_slice(&1_u32.to_le_bytes());
        let found = read_dictionary_drawables(&bytes);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].meshes[0].corners.len()), ("prop", 3));
        let mut other = bytes.clone();
        other[0..4].copy_from_slice(&0_u32.to_le_bytes());
        assert!(read_dictionary_drawables(&other).is_empty());
    }

    #[test]
    fn the_texture_names_of_a_drawable_are_read_from_its_texture_references()
    {
        let mut bytes = vec![0u8; 0x80];
        bytes[0..4].copy_from_slice(&DRAWABLE.to_le_bytes());
        bytes[4..8].copy_from_slice(&1_u32.to_le_bytes());
        bytes[0x10..0x14].copy_from_slice(&TEXTURE_OBJECT.to_le_bytes());
        let name_at = 0x40_u32;
        bytes[0x10 + TEXTURE_OBJECT_NAME..0x14 + TEXTURE_OBJECT_NAME].copy_from_slice(&(0x5000_0000_u32 + name_at).to_le_bytes());
        bytes[0x40..0x48].copy_from_slice(b"wall_tex");
        bytes[0x30..0x34].copy_from_slice(&TEXTURE_OBJECT.to_le_bytes());
        bytes[0x30 + TEXTURE_OBJECT_NAME..0x34 + TEXTURE_OBJECT_NAME].copy_from_slice(&(0x5000_0000_u32 + name_at).to_le_bytes());
        assert_eq!(texture_names_in(&bytes, 0, "own"), vec!["wall_tex".to_string()], "read once and without NULs");
    }
}
