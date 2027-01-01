//! Answers several packages give: a picture, and the identity of the files an
//! answer came from.

use crate::failure::refuse;
use crate::host_files::contained_file_sha256;
use sa_mod_manager_map_drawing::MapDrawing;
use sa_mod_manager_world_scene::{PackedTexture, Shape, World};
use sa_mod_manager_road_network::Road;
use serde_json::{Value, json};

/// Leave bytes in this module's memory for the host to read and return their
/// place as `(ptr << 32) | len`. The host drops the whole module afterwards.
#[allow(clippy::arithmetic_side_effects, unsafe_code)]
pub(crate) fn leak_to_host(mut bytes: Vec<u8>) -> i64
{
    let ptr = bytes.as_mut_ptr();
    let len = bytes.len();
    std::mem::forget(bytes);
    let ptr = ptr as usize as u32;
    let len = u32::try_from(len).unwrap_or(0);
    let packed = (u64::from(ptr) << 32) | u64::from(len);
    return packed as i64;
}

/// Answer `map_image` with pixels that stay in this module's memory. The host
/// copies them out once; putting them in the JSON would hold them three times.
pub fn image_response(width: u32, height: u32, rgba: Vec<u8>) -> Value
{
    let packed = leak_to_host(rgba).to_ne_bytes();
    let packed = u64::from_ne_bytes(packed);
    return json!({
        "image": {
            "width": width,
            "height": height,
            "rgba_ptr": packed >> 32,
            "rgba_len": packed & u64::from(u32::MAX),
        }
    });
}

/// One of the marks a game puts on its map: its name, and its pixels with
/// straight alpha.
pub struct MapIcon
{
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Answer `map_icons`. The pixels stay in this module's memory, as those of a
/// map do.
pub fn icons_response(icons: Vec<MapIcon>) -> Value
{
    let listed = icons.into_iter().map(|icon| {
        let mut answer = image_response(icon.width, icon.height, icon.rgba);
        let mut fields = answer.get_mut("image").map(Value::take).unwrap_or_default();
        if let Some(fields) = fields.as_object_mut()
        {
            fields.insert("name".to_string(), Value::String(icon.name.to_ascii_lowercase()));
        }
        return fields;
    });
    return json!({ "icons": listed.collect::<Vec<Value>>() });
}

/// Answer `map_drawing`. The shapes stay in this module's memory, as the pixels of a
/// picture do.
pub fn drawing_response(drawing: &MapDrawing) -> Value
{
    return json!({ "drawing": left_for_host(drawing.to_bytes()) });
}

/// Leave bytes in this module's memory, and say where they are.
fn left_for_host(bytes: Vec<u8>) -> Value
{
    let packed = u64::from_ne_bytes(leak_to_host(bytes).to_ne_bytes());
    return json!({ "ptr": packed >> 32, "len": packed & u64::from(u32::MAX) });
}

/// Answer `world`.
pub fn world_response(world: &World) -> Value
{
    return json!({ "world": left_for_host(world.to_bytes()) });
}

/// Answer `world` with the wish to be asked about `count` files one by one first. `form` has
/// to be another text whenever a survey of the same file would come out otherwise: the host
/// keeps them for longer than this module.
pub fn surveys_wanted(count: usize, form: &str) -> Value
{
    return json!({ "surveys": { "count": count, "form": form } });
}

/// Answer the question for one survey, in bytes that only this module has to understand.
/// [`crate::host_files::survey`] gives them back.
pub fn survey_response(survey: Vec<u8>) -> Value
{
    return json!({ "survey": left_for_host(survey) });
}

/// Answer `world_shapes`, with one for each name that was asked for.
pub fn shapes_response(shapes: &[Shape]) -> Value
{
    return json!({ "shapes": left_for_host(Shape::all_to_bytes(shapes)) });
}

/// Answer `world_textures`, with those of each name that was asked for.
pub fn textures_response(textures: &[Vec<PackedTexture>]) -> Value
{
    return json!({ "textures": left_for_host(PackedTexture::all_to_bytes(textures)) });
}

/// Answer `map_drawing` with one of `parts` parts. The host asks for each of them, and
/// leaves out what other shapes of a part cover when `finest` says how small a thing is
/// still made out.
pub fn drawing_part_response(drawing: &MapDrawing, parts: usize, finest: Option<f32>) -> Value
{
    let mut answer = if drawing.triangles.is_empty() { json!({ "drawing": null }) } else { drawing_response(drawing) };
    if let Some(answer) = answer.as_object_mut()
    {
        answer.insert("parts".to_string(), json!(parts));
        answer.insert("finest".to_string(), json!(finest));
    }
    return answer;
}

/// Answer `roads`.
pub fn roads_response(roads: Vec<Road>) -> Value
{
    let listed = roads.into_iter().map(|road| return json!({ "ends": road.ends, "kind": road.kind.id(), "one_way": road.one_way, "line": road.line }));
    return json!({ "roads": listed.collect::<Vec<Value>>() });
}

pub fn file_identity(path: &str) -> Value
{
    let hash = contained_file_sha256(path)
        .unwrap_or_else(|| refuse(format!("the game folder has no readable `{path}`")));
    return json!({ "identity": hash });
}

/// Identity of a picture kept in several files: the hash of their hashes, so no
/// second copy of the pixels is needed.
pub fn parts_identity(parts: &[&[u8]]) -> Value
{
    let hashes: Vec<String> = parts
        .iter()
        .map(|part| return sa_mod_manager_content_identity::sha256_bytes(part))
        .collect();
    let identity = sa_mod_manager_content_identity::sha256_bytes(hashes.join(" ").as_bytes());
    return json!({ "identity": identity });
}

/// Identity of the files a codec reads: the one file's hash, or the hash of all
/// their hashes.
pub fn files_identity(paths: &[String]) -> Value
{
    let hashes: Vec<String> = paths
        .iter()
        .map(|path| {
            return contained_file_sha256(path).unwrap_or_else(|| {
                refuse(format!("the game folder has no readable `{path}`"))
            });
        })
        .collect();
    let identity = match hashes.as_slice()
    {
        [only] => only.clone(),
        _ => sa_mod_manager_content_identity::sha256_bytes(hashes.join(" ").as_bytes()),
    };
    return json!({ "identity": identity });
}

/// Paths as the host reads them, with forward slashes.
#[must_use]
pub fn path_strings(paths: Vec<std::path::PathBuf>) -> Vec<String>
{
    return paths
        .into_iter()
        .map(|path| return path.to_string_lossy().replace('\\', "/"))
        .collect();
}
