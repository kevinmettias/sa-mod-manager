//! The responses of `world`, `world_shapes` and `world_textures`: what a game's world is
//! made of, which the module leaves in its memory as bytes.

use sa_mod_manager_world_scene::{PackedTexture, Shape, World};
use serde::Deserialize;

use crate::memory_place::MemoryPlace;

/// Each of the three answers names what it brings; the others stay away.
#[derive(Deserialize)]
struct WorldResponse
{
    #[serde(default)]
    world: Option<MemoryPlace>,
    #[serde(default)]
    shapes: Option<MemoryPlace>,
    #[serde(default)]
    textures: Option<MemoryPlace>,
}

fn response(text: &str) -> Result<WorldResponse, String>
{
    return serde_json::from_str(text).map_err(|err| return err.to_string());
}

pub(crate) fn decode_world(text: &str, memory: &[u8]) -> Result<Option<World>, String>
{
    let place = response(text)?.world;
    return place.map(|place| return World::from_bytes(place.bytes("the world", memory)?)).transpose();
}

/// `asked` is how many shapes the module was asked for. It can answer with the first ones
/// only, when all of them are more than it can hand over at once.
pub(crate) fn decode_shapes(text: &str, memory: &[u8], asked: usize) -> Result<Option<Vec<Shape>>, String>
{
    let place = response(text)?.shapes;
    let shapes = place.map(|place| return Shape::all_from_bytes(place.bytes("the shapes", memory)?)).transpose()?;
    return all_of("shapes", shapes, asked);
}

/// `asked` is how many places the module was asked for the textures of. It can answer with
/// the first ones only as well.
pub(crate) fn decode_textures(text: &str, memory: &[u8], asked: usize) -> Result<Option<Vec<Vec<PackedTexture>>>, String>
{
    let place = response(text)?.textures;
    let textures = place.map(|place| return PackedTexture::all_from_bytes(place.bytes("the textures", memory)?)).transpose()?;
    return all_of("sets of textures", textures, asked);
}

fn all_of<T>(what: &str, answered: Option<Vec<T>>, asked: usize) -> Result<Option<Vec<T>>, String>
{
    return match answered
    {
        Some(answered) if answered.len() > asked || (answered.is_empty() && asked > 0) =>
        {
            Err(format!("{} {what} for {asked} names", answered.len()))
        }
        answered => Ok(answered),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use sa_mod_manager_world_scene::{Model, Placed};

    #[test]
    fn the_world_and_its_shapes_are_copied_out_of_the_module()
    {
        let model = Model { shape: "a".to_string(), textures: "b".to_string(), middle: [0.0; 3], reach: 1.0 };
        let placed = Placed { model: 0, place: [1.0, 2.0, 3.0], turn: [0.0, 0.0, 0.0, 1.0] };
        let world = World { models: vec![model], placed: vec![placed], ..World::default() };
        let (bytes, shapes) = (world.to_bytes(), Shape::all_to_bytes(&[Shape::default()]));
        let memory = [vec![7; 8], bytes.clone(), shapes.clone()].concat();
        let answer = |name: &str, ptr: usize, len: usize| return format!(r#"{{"{name}":{{"ptr":{ptr},"len":{len}}}}}"#);
        assert_eq!(decode_world(&answer("world", 8, bytes.len()), &memory), Ok(Some(world)));
        assert!(decode_world(&answer("world", 9, bytes.len()), &memory).is_err());
        assert_eq!(decode_world(r#"{"world":null}"#, &memory), Ok(None));
        let place = answer("shapes", 8_usize.saturating_add(bytes.len()), shapes.len());
        assert_eq!(decode_shapes(&place, &memory, 1), Ok(Some(vec![Shape::default()])));
        assert_eq!(decode_shapes(&place, &memory, 2).map(|shapes| return shapes.map(|shapes| return shapes.len())), Ok(Some(1)), "the other one is asked for again");
        assert!(decode_shapes(&place, &memory, 0).expect_err("nobody asked").contains("1 shapes for 0 names"));
        assert_eq!(decode_textures(r#"{"textures":null}"#, &memory, 3), Ok(None));
    }
}
