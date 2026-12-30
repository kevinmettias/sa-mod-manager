//! A first world of GTA V put together in memory from what was read of one district: the
//! things that the map files place, the drawables their model hashes name, and the textures
//! the names of those drawables choose.

use std::collections::{BTreeMap, BTreeSet};

use sa_mod_manager_world_scene::{Model, PackedTexture, Placed, Shape, World};

use super::drawables::Drawable;
use super::model_textures::{mesh_texture_names_for, packed_texture, shape_of};
use super::placements::Placement;
use super::world_textures::WorldTexture;
use crate::jooat::stat_hash;

/// A world built from one district: the world itself, whose models are named by their
/// drawable's name, and the shapes and packed textures under those names.
pub struct BuiltWorld
{
    pub world: World,
    pub shapes: BTreeMap<String, Shape>,
    pub textures: BTreeMap<String, PackedTexture>,
    /// How many things were placed whose model was not among the drawables read.
    pub without_model: usize,
}

/// Put a world together: every placed model that a drawable was read for becomes a model of
/// the world, its shape worn with the texture its name chooses among `textures`; every place
/// of it becomes a thing that stands there, unturned. Models with no drawable are counted in
/// `without_model`.
#[must_use]
pub fn build_world(placements: &[Placement], drawables: &[Drawable], textures: &[WorldTexture]) -> BuiltWorld
{
    let model_of = |name: &str| return stat_hash(name);
    let drawable_of: BTreeMap<u32, &Drawable> = drawables.iter().map(|drawable| return (model_of(&drawable.name), drawable)).collect();
    let mut world = World::default();
    let (mut shapes, mut packed) = (BTreeMap::new(), BTreeMap::new());
    let mut index_of: BTreeMap<u32, u32> = BTreeMap::new();
    let mut without_model = 0usize;
    let mut placed_hashes: BTreeSet<u32> = BTreeSet::new();
    for placement in placements
    {
        if placement.is_parking && placement.model == 0
        {
            continue;
        }
        placed_hashes.insert(placement.model);
    }
    for placement in placements
    {
        if placement.is_parking && placement.model == 0
        {
            continue;
        }
        let number = match index_of.get(&placement.model)
        {
            Some(&number) => number,
            None =>
            {
                let Some(drawable) = drawable_of.get(&placement.model) else
                {
                    if placed_hashes.remove(&placement.model)
                    {
                        without_model = without_model.saturating_add(placements.iter().filter(|other| return other.model == placement.model).count());
                    }
                    continue;
                };
                let named: Vec<&str> = textures.iter().map(|texture| return texture.name.as_str()).collect();
                let picks = mesh_texture_names_for(&drawable.name, drawable, &named);
                let mesh_names: Vec<String> = picks.iter().map(|pick| return pick.map_or_else(String::new, str::to_string)).collect();
                let shape = shape_of(drawable, &mesh_names.join(","));
                let (middle, reach) = bounds(&shape);
                let mut worn: Vec<&str> = Vec::new();
                for pick in picks.iter().flatten()
                {
                    if worn.contains(pick)
                    {
                        continue;
                    }
                    worn.push(pick);
                    if let Some(texture) = textures.iter().find(|texture| return texture.name == *pick)
                    {
                        packed.insert(texture.name.clone(), packed_texture(texture));
                    }
                }
                let number = u32::try_from(world.models.len()).unwrap_or(u32::MAX);
                world.models.push(Model { shape: drawable.name.clone(), textures: worn.join(" "), middle, reach });
                shapes.insert(drawable.name.clone(), shape);
                index_of.insert(placement.model, number);
                number
            }
        };
        world.placed.push(Placed { model: number, place: placement.place, turn: [0.0, 0.0, 0.0, 1.0] });
    }
    return BuiltWorld { world, shapes, textures: packed, without_model };
}

/// The middle of a ball around a shape and how far it reaches.
fn bounds(shape: &Shape) -> ([f32; 3], f32)
{
    let Some(first) = shape.places.first().copied() else
    {
        return ([0.0; 3], 0.0);
    };
    let (least, most) = shape.places.iter().fold((first, first), |(least, most), place| return ([least[0].min(place[0]), least[1].min(place[1]), least[2].min(place[2])], [most[0].max(place[0]), most[1].max(place[1]), most[2].max(place[2])]));
    let middle = [f32::midpoint(least[0], most[0]), f32::midpoint(least[1], most[1]), f32::midpoint(least[2], most[2])];
    let reach = (most[0] - least[0]).hypot(most[1] - least[1]).hypot(most[2] - least[2]) * 0.5;
    return (middle, reach);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::drawables::{DrawableCorner, DrawableMesh};
    use super::super::world_textures::BlockForm;

    fn drawable(name: &str) -> Drawable
    {
        let corner = DrawableCorner { place: [0.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], texture: [0.0, 1.0] };
        return Drawable {
            name: name.to_string(),
            textures: Vec::new(),
            meshes: vec![DrawableMesh { corners: vec![corner, DrawableCorner { place: [2.0, 0.0, 0.0], ..corner }, DrawableCorner { place: [0.0, 2.0, 0.0], ..corner }], triangles: vec![[0, 1, 2]], textures: Vec::new(), diffuse: None }],
        };
    }

    #[test]
    fn placed_things_become_models_with_their_shapes_and_textures()
    {
        let model = drawable("prop");
        let hash = stat_hash("prop");
        let placements = [
            Placement { model: hash, place: [10.0, 20.0, 30.0], is_parking: false },
            Placement { model: hash, place: [40.0, 50.0, 60.0], is_parking: false },
            Placement { model: 0x1234, place: [1.0, 2.0, 3.0], is_parking: false },
        ];
        let textures = [WorldTexture { name: "prop".to_string(), width: 4, height: 4, rgba: vec![0; 64], dictionary: 0, block: 0, packed: vec![7; 8], form: BlockForm::Bc1 }];
        let built = build_world(&placements, &[model], &textures);
        assert_eq!(built.world.models.len(), 1);
        assert_eq!(built.world.placed.len(), 2, "only the two things with a drawable stand");
        assert_eq!(built.world.placed[1], Placed { model: 0, place: [40.0, 50.0, 60.0], turn: [0.0, 0.0, 0.0, 1.0] });
        assert_eq!(built.without_model, 1);
        assert_eq!(built.shapes.get("prop").map(|shape| return shape.places.len()), Some(3));
        let packed = built.textures.get("prop").expect("its texture");
        assert_eq!((packed.width, packed.sizes[0].len()), (4, 8));
        let model = &built.world.models[0];
        assert!(model.middle.iter().all(|part| return part.abs() <= 2.0) && model.reach > 1.0, "{model:?}");
    }
}
