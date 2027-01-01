//! The shapes of GTA V Enhanced's world, unpacked: single models (`.ydr`), dictionaries of
//! several (`.ydd`) and things that can break (`.yft`), with the corners and triangles of their
//! geometries. The layout is in `docs/formats/gta-v-save.md`, "A drawable of the Enhanced
//! edition" and "A corner and a triangle of the Enhanced edition".

mod terrain;

use sa_mod_manager_world_scene::PackedTexture;

use super::resource::system_offset;
use crate::jooat::stat_hash;
use crate::{read_u16_le, read_u32_le};

/// The first number of an unpacked drawable of the Enhanced edition, and of a drawable
/// dictionary that holds several of them.
pub(super) const DRAWABLE: u32 = 0x4068_c7f0;
pub(super) const DICTIONARY: u32 = 0x4068_e798;
/// The same of a thing that can break, and of the shape it has while it is whole.
pub(super) const FRAGMENT: u32 = 0x4068_c7a0;
const WHOLE_SHAPE: u32 = 0x406e_5710;
/// A dictionary has the hashes of its models' names, how many there are, and the models in the
/// same order. The name inside each of them is that of the dictionary, for all the same.
const HASHES: usize = 0x20;
const HASH_COUNT: usize = 0x28;
const LISTED: usize = 0x30;
/// What can break has its shape and its name here, as `pack:/prop_bin`.
const FRAGMENT_SHAPE: usize = 0x30;
const FRAGMENT_NAME: usize = 0x58;
/// What says how a drawable looks, and in there its own textures.
const SHADER_GROUP: usize = 0x10;
const OWN_TEXTURES: usize = 0x08;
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
/// A G9 vertex buffer points to a declaration with 52 offsets, 52 strides and
/// 52 formats. Position, normal and the first UV set have semantic slots 0, 4, 28.
/// Tangents, a second colour and extra UV sets can all change the vertex layout.
const GEOMETRY_VERTEX_BUFFER: usize = 0x18;
const VERTEX_DECLARATION: usize = 0x38;
const FORMAT_TABLE: usize = 52 * 5;
const FLOAT3: u8 = 6;
const FLOAT2: u8 = 16;
/// The original compact layout when no declaration is available.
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
    /// Natural and artificial ambient light combined for the daylight map.
    pub ambient: u8,
    /// Opacity of the first vertex colour, used to feather decals.
    pub alpha: u8,
}

/// One geometry of a model: its corners, and the corners of each triangle in order.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawableMesh
{
    /// A terrain layer uses only its vertex blend weight for coverage.
    pub terrain: bool,
    pub corners: Vec<DrawableCorner>,
    pub triangles: Vec<[u16; 3]>,
    /// The texture names the material this geometry draws with points at, in slot order.
    pub textures: Vec<String>,
    /// The texture its material names as its diffuse (albedo) sheet, if it names one.
    pub diffuse: Option<String>,
    /// The shader's render bucket. Decals (2) also use per-vertex opacity.
    pub render_bucket: u8,
}

/// A drawable that was read: its name without the `.#dr` ending, which the model's hash is over,
/// its geometries in order, and the texture names its shaders point at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawable
{
    /// The ball around it, in its own metres, from its corners. What the file says of it lies
    /// half a kilometre beside some pieces of the ground.
    pub middle: [f32; 3],
    pub reach: f32,
    /// Control maps sampled with the second UV set when building the shape.
    pub masks: Vec<String>,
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
const RENDER_BUCKET: usize = 0x39;
const MODEL_SHADER_MAPPING: usize = 0x20;
/// The bytes before the parameters in a parameter table: how many buffers, textures and so on.
const PARAM_INFOS_HEADER: usize = 8;
const MOST_MATERIALS: usize = 64;
const MOST_PARAMS: usize = 64;
const MOST_TEXTURES_IN_MATERIAL: usize = 32;
/// The parameter names of the diffuse (albedo) sheet of a material in the newer format.
const FOAM_SAMPLER: u32 = 2_277_761_961;
const DIFFUSE_PARAMS: [u32; 6] = [3_370_697_346, 756_347_250, 3_464_205_966, 934_209_648, 1_220_611_861, FOAM_SAMPLER];

/// The additive window sheets and distant lighting shell belong over the
/// real windows at night. An opaque daytime pass turns the walls black.
fn lighting_overlay(shader: u32, diffuse: Option<&str>) -> bool
{
    const EMISSIVE_SHELL: u32 = 0x92c0_06a9;
    const EMISSIVE: u32 = 0x8f24_5469;
    const EMISSIVE_SPEC: u32 = 0xe3a6_9ef4;
    const EMISSIVE_NIGHT: u32 = 0xb08c_6435;
    if shader == EMISSIVE_SHELL
    {
        return true;
    }
    return matches!(shader, EMISSIVE | EMISSIVE_SPEC | EMISSIVE_NIGHT)
        && diffuse.is_some_and(|name| {
            let name = name.to_ascii_lowercase();
            let window = name.contains("window") || name.contains("glasswall");
            // Some glass has separate _d and _em sheets, including at
            // the marina. Only the latter is the nighttime light pass.
            let glow = name.contains("emissive") || name.split('_').any(|word| return matches!(word, "em" | "em2"));
            return name.contains("emissive_shell") || (window && glow);
        });
}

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
fn material_textures(bytes: &[u8], entry: usize, terrain: &mut terrain::Layers) -> (Option<String>, Vec<String>)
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
        terrain.bind(hash, &name);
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

struct Material
{
    diffuse: Option<String>,
    textures: Vec<String>,
    bucket: u8,
    shader: u32,
    terrain: terrain::Layers,
}

/// The materials of the shader group whose tag lies in `from..to`, each a diffuse sheet name
/// and its texture names. A model numbers the material of each geometry in its shader mapping.
fn materials_in(bytes: &[u8], from: usize) -> Vec<Material>
{
    // In a dictionary the material group may precede its drawable or be
    // shared. Follow the drawable's pointer before looking for a local tag.
    let mut shader = from.checked_add(0x10).and_then(|field| return system_offset(bytes, field))
        .filter(|at| return read_u32_le(bytes, *at) == Some(SHADER));
    let mut at = from;
    let to = if shader.is_none() { next_drawable_in(bytes, from).unwrap_or(bytes.len()) } else { from };
    while shader.is_none() && at.saturating_add(4) <= to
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
        let mut terrain = terrain::Layers::default();
        let (diffuse, textures) = entry.map_or_else(|| return (None, Vec::new()), |entry| return material_textures(bytes, entry, &mut terrain));
        // Bucket zero also uses BC3, but stores non-opacity data in alpha.
        let bucket = entry.and_then(|entry| return bytes.get(entry.checked_add(RENDER_BUCKET)?));
        let shader = entry.and_then(|entry| return read_u32_le(bytes, entry)).unwrap_or_default();
        all.push(Material { diffuse, textures, bucket: bucket.copied().unwrap_or(0), shader, terrain });
    }
    return all;
}

/// Read the drawable that begins at `at` of an unpacked resource. Anything that does not read
/// as one gives `None`; a geometry that does not read is left out, and the rest is given. Its
/// name loses its `.#dr` or `.#dd` ending.
#[must_use]
pub fn read_drawable_at(bytes: &[u8], at: usize) -> Option<Drawable>
{
    return with_masks(bytes, at, &[]);
}

pub(super) fn with_masks(bytes: &[u8], at: usize, masks: &[PackedTexture]) -> Option<Drawable>
{
    let full = match read_u32_le(bytes, at)?
    {
        DRAWABLE => text_at(bytes, at.checked_add(NAME_POINTER)?)?,
        // Its name is that of the thing it belongs to.
        WHOLE_SHAPE => String::new(),
        _ => return None,
    };
    let name = full.strip_suffix(".#dr").or_else(|| return full.strip_suffix(".#dd")).map_or(full.clone(), str::to_string);
    let mut numbered: Vec<(DrawableMesh, usize, usize)> = Vec::new();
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
                numbered.push((mesh, material, geometry));
            }
        }
    }
    let materials = materials_in(bytes, at);
    let mut used = Vec::new();
    let mut meshes = Vec::with_capacity(numbered.len());
    for (mut mesh, material, geometry) in numbered
    {
        if let Some(material) = materials.get(material)
        {
            if lighting_overlay(material.shader, material.diffuse.as_deref())
            {
                continue;
            }
            mesh.render_bucket = material.bucket;
            mesh.diffuse = material.diffuse.clone();
            mesh.textures = material.textures.clone();
            if let Some(layers) = material.terrain.surfaces(bytes, geometry, &mesh, masks, &mut used)
            {
                meshes.extend(layers);
                continue;
            }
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
    let (middle, reach) = ball_around(&meshes);
    return Some(Drawable { middle, reach, name, meshes, textures, masks: used });
}

/// The middle of the box around all corners, and how far the farthest of them is from there.
fn ball_around(meshes: &[DrawableMesh]) -> ([f32; 3], f32)
{
    let places = || return meshes.iter().flat_map(|mesh| return &mesh.corners).map(|corner| return corner.place).filter(|place| return place.iter().all(|part| return part.is_finite()));
    let Some(first) = places().next() else
    {
        return ([0.0; 3], 0.0);
    };
    let (mut least, mut most) = (first, first);
    for place in places()
    {
        for ((least, most), part) in least.iter_mut().zip(&mut most).zip(place)
        {
            (*least, *most) = (least.min(part), most.max(part));
        }
    }
    let middle = [f32::midpoint(least[0], most[0]), f32::midpoint(least[1], most[1]), f32::midpoint(least[2], most[2])];
    let away = |place: [f32; 3]| return place.iter().zip(middle).map(|(part, middle)| return (part - middle) * (part - middle)).sum::<f32>();
    return (middle, places().map(away).fold(0.0, f32::max).sqrt());
}

/// Where the lists of the textures begin that the drawables of a resource bring themselves,
/// that of the one at `inner` first. Their pixels all lie behind each other.
pub(super) fn own_dictionaries(bytes: &[u8], inner: usize) -> Option<Vec<usize>>
{
    let of = |drawable: usize| {
        let shader = system_offset(bytes, drawable.checked_add(SHADER_GROUP)?)?;
        return system_offset(bytes, shader.checked_add(OWN_TEXTURES)?);
    };
    let mut all = vec![of(inner)?];
    if read_u32_le(bytes, 0) == Some(DICTIONARY)
    {
        let list = system_offset(bytes, LISTED)?;
        let others = (0..usize::from(read_u16_le(bytes, HASH_COUNT)?)).filter_map(|place| return of(system_offset(bytes, list.checked_add(place.checked_mul(LIST_ENTRY)?)?)?));
        all.extend(others);
    }
    return Some(all);
}

/// The text that the pointer at `at` leads to.
fn text_at(bytes: &[u8], at: usize) -> Option<String>
{
    let raw = bytes.get(system_offset(bytes, at)?..)?.split(|byte| return *byte == 0).next()?;
    return Some(String::from_utf8_lossy(raw).to_string());
}

/// A drawable with the hash that the things of the world name it by, and where in the bytes of
/// its resource it begins.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedDrawable
{
    pub model: u32,
    pub inner: usize,
    pub drawable: Drawable,
}

/// Every drawable of an unpacked resource: the one of a single model or of a thing that can
/// break, and all that a dictionary lists. Nothing for any other resource.
#[must_use]
pub fn drawables_in(bytes: &[u8]) -> Vec<NamedDrawable>
{
    let named = |model: Option<u32>, inner: usize| {
        let drawable = read_drawable_at(bytes, inner)?;
        return Some(NamedDrawable { model: model.unwrap_or_else(|| return stat_hash(&drawable.name)), inner, drawable });
    };
    return match read_u32_le(bytes, 0)
    {
        Some(DRAWABLE) => named(None, 0).into_iter().collect(),
        Some(FRAGMENT) => of_fragment(bytes).into_iter().collect(),
        Some(DICTIONARY) =>
        {
            let (Some(hashes), Some(list)) = (system_offset(bytes, HASHES), system_offset(bytes, LISTED)) else
            {
                return Vec::new();
            };
            let listed = |place: usize| {
                let model = read_u32_le(bytes, hashes.checked_add(place.checked_mul(4)?)?)?;
                return named(Some(model), system_offset(bytes, list.checked_add(place.checked_mul(LIST_ENTRY)?)?)?);
            };
            (0..usize::from(read_u16_le(bytes, HASH_COUNT).unwrap_or(0))).filter_map(listed).collect()
        }
        _ => Vec::new(),
    };
}

fn of_fragment(bytes: &[u8]) -> Option<NamedDrawable>
{
    let full = text_at(bytes, FRAGMENT_NAME)?;
    let name = full.rsplit('/').next()?.split('.').next()?.to_string();
    let inner = system_offset(bytes, FRAGMENT_SHAPE)?;
    let drawable = Drawable { name, ..read_drawable_at(bytes, inner)? };
    return Some(NamedDrawable { model: stat_hash(&drawable.name), inner, drawable });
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

struct VertexLayout
{
    position: usize,
    normal: Option<usize>,
    uv: usize,
    mask_uv: Option<usize>,
    color: Option<usize>,
    blend: Option<usize>,
}

impl VertexLayout
{
    fn read(bytes: &[u8], geometry: usize, stride: usize) -> Option<Self>
    {
        let buffer = system_offset(bytes, geometry.checked_add(GEOMETRY_VERTEX_BUFFER)?);
        let Some(declaration) = buffer.and_then(|at| return system_offset(bytes, at.checked_add(VERTEX_DECLARATION)?)) else
        {
            return (stride == CORNER_BYTES).then_some(Self { position: CORNER_PLACE, normal: Some(CORNER_NORMAL), uv: CORNER_TEXTURE, mask_uv: None, color: None, blend: None });
        };
        let table = bytes.get(declaration..)?;
        let field = |slot: usize, format: u8, length: usize| {
            if *table.get(FORMAT_TABLE.checked_add(slot)?)? != format
            {
                return None;
            }
            let offset = usize::try_from(read_u32_le(table, slot.checked_mul(4)?)?).ok()?;
            return (offset.checked_add(length)? <= stride).then_some(offset);
        };
        return Some(Self {
            position: field(0, FLOAT3, 12)?,
            normal: field(4, FLOAT3, 12),
            uv: field(28, FLOAT2, 8)?,
            mask_uv: field(29, FLOAT2, 8),
            // COLOR0, packed RGBA8 UNORM.
            color: field(24, 28, 4),
            blend: field(25, 28, 4),
        });
    }
}

fn geometry_at(bytes: &[u8], at: usize) -> Option<DrawableMesh>
{
    let index_count = usize::try_from(read_u32_le(bytes, at.checked_add(GEOMETRY_INDEX_COUNT)?)?).ok()?;
    let corner_count = usize::from(read_u16_le_at(bytes, at.checked_add(GEOMETRY_CORNER_COUNT)?)?);
    let stride = usize::from(read_u16_le_at(bytes, at.checked_add(GEOMETRY_STRIDE)?)?);
    if stride == 0 || corner_count > MOST_CORNERS || index_count > MOST_INDICES || index_count % 3 != 0
    {
        return None;
    }
    let layout = VertexLayout::read(bytes, at, stride)?;
    let data_at = at.checked_add(GEOMETRY_CORNER_DATA)?;
    let corner_data = system_offset(bytes, data_at)?;
    let corners: Vec<DrawableCorner> = bytes
        .get(corner_data..corner_data.checked_add(corner_count.checked_mul(stride)?)?)?
        .chunks_exact(stride)
        .map(|corner| -> Option<DrawableCorner> {
            let color = layout.color.and_then(|offset| return corner.get(offset..)?.first_chunk::<4>());
            return Some(DrawableCorner {
                place: floats(corner, layout.position)?,
                ambient: color.map_or(u8::MAX, |[red, green, ..]| return red.saturating_add(*green)),
                alpha: color.map_or(u8::MAX, |rgba| return rgba[3]),
                normal: layout.normal.and_then(|offset| return floats(corner, offset)).unwrap_or([0.0, 0.0, 1.0]),
                texture: [number(corner, layout.uv)?, number(corner, layout.uv.checked_add(4)?)?],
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
    return (!corners.is_empty() && !triangles.is_empty()).then_some(DrawableMesh { terrain: false, corners, triangles, textures: Vec::new(), diffuse: None, render_bucket: 0 });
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
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
pub(super) mod tests
{
    use super::*;

    /// A small unpacked drawable of one model with one geometry of one triangle, beginning at
    /// `base` in the bytes it is given.
    pub(in super::super) fn candidate_at(base: usize) -> Vec<u8>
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
    fn daylight_keeps_the_facade_and_neon_signs_but_not_window_overlays()
    {
        assert!(lighting_overlay(0x92c0_06a9, Some("VB_05_Emissive_shell")));
        assert!(lighting_overlay(0x8f24_5469, Some("im_emissive_window_002")));
        assert!(lighting_overlay(0x8f24_5469, Some("VB1_39_AS_towers_windows_em")));
        assert!(lighting_overlay(0x8f24_5469, Some("air_glasswall_d_em2_lod")));
        assert!(!lighting_overlay(0x38dd_00df, Some("VB1_39_AS_towers_windows_d")));
        assert!(!lighting_overlay(0x8f24_5469, Some("shop_sign_em")));
        assert!(!lighting_overlay(0x8f24_5469, Some("neon_sign")));
        assert!(!lighting_overlay(0xe4df_46d5, Some("building_windows")));
    }

    #[test]
    fn a_drawable_gives_its_name_corners_and_triangles()
    {
        let found = read_drawable_at(&candidate_at(0), 0).expect("it reads");
        assert_eq!(found.name, "prop");
        assert_eq!(found.meshes.len(), 1);
        let mesh = &found.meshes[0];
        assert_eq!(mesh.corners.len(), 3);
        assert_eq!(mesh.corners[1], DrawableCorner { ambient: 255, alpha: 255, place: [4.0, 2.0, 3.0], normal: [0.0, 0.0, 1.0], texture: [0.25, 0.75] });
        assert_eq!(mesh.triangles, [[0, 1, 2]]);
        assert_eq!(found.middle, [2.5, 3.5, 3.0]);
        assert!((found.reach - 4.5_f32.sqrt()).abs() < 0.001, "the corners say how far it reaches");
    }

    #[test]
    fn declared_vertices_use_their_own_stride_and_first_uv()
    {
        for (stride, uv) in [(24_u16, 16_u32), (40, 32), (52, 44), (64, 32), (68, 36)]
        {
            let mut bytes = candidate_at(0);
            bytes.resize(0x800, 0);
            let geometry = 0x180;
            let declaration = 0x440;
            let put = |bytes: &mut [u8], at: usize, value: u32| bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
            put(&mut bytes, geometry + GEOMETRY_VERTEX_BUFFER, 0x5000_0400);
            put(&mut bytes, 0x400 + VERTEX_DECLARATION, 0x5000_0440);
            put(&mut bytes, geometry + GEOMETRY_CORNER_DATA, 0x5000_0600);
            put(&mut bytes, geometry + GEOMETRY_STRIDE, u32::from(stride));
            bytes[declaration + FORMAT_TABLE] = FLOAT3;
            bytes[declaration + FORMAT_TABLE + 28] = FLOAT2;
            bytes[declaration + FORMAT_TABLE + 24] = 28;
            put(&mut bytes, declaration + 24 * 4, uv - 4);
            put(&mut bytes, declaration + 28 * 4, uv);
            for corner in 0..3
            {
                let old = 0x200 + corner * 36;
                let new = 0x600 + corner * usize::from(stride);
                bytes.copy_within(old..old + 12, new);
                bytes.copy_within(old + 28..old + 36, new + uv as usize);
                bytes[new + uv as usize - 4..new + uv as usize].copy_from_slice(&[53, 26, 180, 63]);
            }
            let mesh = geometry_at(&bytes, geometry).expect("valid declaration");
            assert_eq!(mesh.corners[2].place, [4.0, 5.0, 3.0]);
            assert_eq!(mesh.corners[2].texture, [0.25, 0.75]);
            assert_eq!(mesh.corners[2].alpha, 63);
            assert_eq!(mesh.corners[2].ambient, 79);
            put(&mut bytes, declaration + 28 * 4, u32::from(stride) - 4);
            assert!(geometry_at(&bytes, geometry).is_none(), "UV cannot spill into the next vertex");
        }
    }

    #[test]
    fn anything_that_is_no_drawable_gives_none()
    {
        assert!(read_drawable_at(&[], 0).is_none());
        assert!(read_drawable_at(&[0; 0x400], 0).is_none());
    }

    /// Put a drawable's bytes at `inner` behind some head, with every pointer moved along.
    fn behind(head: &[u8], drawable: &[u8]) -> Vec<u8>
    {
        return [head, drawable.get(head.len()..).unwrap_or_default()].concat();
    }

    #[test]
    fn a_dictionary_names_its_models_by_hashes_and_not_by_the_name_inside_them()
    {
        let inner = 0x80;
        let put = |bytes: &mut [u8], at: usize, value: u32| bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        let mut head = vec![0u8; inner];
        put(&mut head, 0, DICTIONARY);
        put(&mut head, 4, 1);
        put(&mut head, HASHES, 0x5000_0040);
        put(&mut head, HASH_COUNT, 3);
        put(&mut head, LISTED, 0x5000_0050);
        for (place, hash) in [0xaaaa_u32, 0xbbbb, 0xcccc].into_iter().enumerate()
        {
            put(&mut head, 0x40 + place * 4, hash);
        }
        // The same drawable twice, and one that is not there.
        for place in 0..2
        {
            put(&mut head, 0x50 + place * 8, 0x5000_0000 | inner as u32);
        }
        let found = drawables_in(&behind(&head, &candidate_at(inner)));
        assert_eq!(found.iter().map(|named| return (named.model, named.inner, named.drawable.name.as_str())).collect::<Vec<_>>(), [(0xaaaa, inner, "prop"), (0xbbbb, inner, "prop")]);
        assert_eq!(found[0].drawable.meshes[0].corners.len(), 3);
        let single = drawables_in(&candidate_at(0));
        assert_eq!((single.len(), single[0].model), (1, stat_hash("prop")));
        assert!(drawables_in(&[]).is_empty() && drawables_in(&[0; 0x400]).is_empty());
    }

    #[test]
    fn what_can_break_is_its_whole_shape_under_its_own_name()
    {
        let inner = 0x80;
        let mut bytes = behind(&[0u8; 0x80], &candidate_at(inner));
        let put = |bytes: &mut [u8], at: usize, value: u32| bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(&mut bytes, 0, FRAGMENT);
        put(&mut bytes, 4, 1);
        put(&mut bytes, FRAGMENT_SHAPE, 0x5000_0000 | inner as u32);
        put(&mut bytes, FRAGMENT_NAME, 0x5000_0060);
        bytes[0x60..0x60 + 15].copy_from_slice(b"pack:/prop_bin\0");
        put(&mut bytes, inner, WHOLE_SHAPE);
        let found = drawables_in(&bytes);
        assert_eq!(found.iter().map(|named| return (named.model, named.drawable.name.as_str())).collect::<Vec<_>>(), [(stat_hash("prop_bin"), "prop_bin")]);
        assert_eq!(read_drawable_at(&bytes, inner).expect("it is read again").meshes, found[0].drawable.meshes);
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
