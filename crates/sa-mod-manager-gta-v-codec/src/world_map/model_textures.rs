//! Which of a district's textures stands a model on, until the drawable's own binding to its
//! texture dictionary is read: the texture with the model's name, or the district's texture of
//! the material the model's name tells (its emissive shell, its ground, its LOD sheet).

use sa_mod_manager_world_scene::{Face, PackedTexture, PixelForm, Shape, Surface};

use super::drawables::Drawable;
use super::world_textures::{BlockForm, WorldTexture};

/// The texture a model of `model` (without `.#dr` or `.#dd`) is given among `textures`.
///
/// # Rules
///
/// - A texture with exactly the model's name first, then the same name with `_s` or `_lod`.
/// - A model whose name says `emissive` takes `<district>_emissive_shell`.
/// - One that says `ground` or `decal` takes `<district>_ground_lod`, `<district>_ground_lod_s` or
///   `<district>_ground`.
/// - Anything else of the district takes `<district>_superlod`, `<district>_lod` or any texture
///   whose name begins with the district's.
///
/// The district is the first two parts of the model's name between underscores (`hw1_01`).
#[must_use]
pub fn best_texture<'a>(model: &str, textures: &[&'a WorldTexture]) -> Option<&'a WorldTexture>
{
    return best_texture_for(model, &[], textures);
}

/// The same as [`best_texture`], told the texture names the drawable itself points at: one of
/// those that the scan found comes before anything the model's name alone would guess.
#[must_use]
pub fn best_texture_for<'a>(model: &str, referenced: &[String], textures: &[&'a WorldTexture]) -> Option<&'a WorldTexture>
{
    let lower = model.to_ascii_lowercase();
    let find = |wanted: &str| return textures.iter().find(|texture| return texture.name.to_ascii_lowercase() == wanted).copied();
    for candidate in [lower.clone(), format!("{lower}_s"), format!("{lower}_lod"), format!("{lower}_shell")]
    {
        if let Some(found) = find(&candidate)
        {
            return Some(found);
        }
    }
    if let Some(name) = choose_referenced(&lower, referenced, textures.iter().map(|texture| return texture.name.as_str()))
    {
        return textures.iter().find(|texture| return texture.name == name).copied();
    }
    let district: String = lower.split('_').take(2).collect::<Vec<&str>>().join("_");
    if district.is_empty()
    {
        return None;
    }
    let after = |suffix: &str| return textures.iter().find(|texture| {
        let lower = texture.name.to_ascii_lowercase();
        return lower.starts_with(&district) && lower.ends_with(suffix);
    }).copied();
    // A texture that shares three or more words with the model's name is the one it is named for.
    let sharing = choose_shared(&lower, &district, textures.iter().map(|texture| return texture.name.as_str()));
    if let Some((name, words)) = sharing
        && words >= 3
    {
        return textures.iter().find(|texture| return texture.name == name).copied();
    }
    let of_material = if lower.contains("emissive")
    {
        vec![format!("{district}_emissive_shell"), format!("{district}_emissive")]
    }
    else if lower.contains("ground") || lower.contains("decal")
    {
        vec![format!("{district}_ground_lod"), format!("{district}_ground_lod_s"), format!("{district}_ground")]
    }
    else
    {
        vec![format!("{district}_superlod"), format!("{district}_superlod_s"), format!("{district}_lod"), format!("{district}_ground_lod")]
    };
    for wanted in &of_material
    {
        if let Some(found) = find(wanted)
        {
            return Some(found);
        }
    }
    if lower.contains("emissive") && let Some(found) = after("_emissive_shell")
    {
        return Some(found);
    }
    let best = sharing.map(|(name, _)| return name).or_else(|| return choose_shared(&lower, &district, textures.iter().map(|texture| return texture.name.as_str())).map(|(name, _)| return name));
    return best.or_else(|| return choose_anywhere(&lower, textures.iter().map(|texture| return texture.name.as_str()))).and_then(|name| return textures.iter().find(|texture| return texture.name == name).copied());
}

/// How many words the model's name and a texture's have in common, wherever they stand.
fn common_words(model: &str, texture: &str) -> usize
{
    return model.split('_').filter(|word| return !word.is_empty() && texture.split('_').any(|other| return other == *word)).count();
}

/// Whether a texture is a lookup strip decals take their colours from, not a surface's own
/// picture: those end in `_pal` and would paint a model in its palette's bright squares.
fn is_palette(name: &str) -> bool
{
    return name.to_ascii_lowercase().ends_with("_pal");
}

/// Whether a texture is an auxiliary map (a normal or reflection sheet), never the surface's own.
fn is_auxiliary(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower.ends_with("_n") || lower.ends_with("_nm") || lower.ends_with("_nrm") || lower.ends_with("_spec");
}

/// The texture the drawable points at that suits the model best: the one sharing the most words
/// with the model's name, the better ranked one of the ties. Palettes and auxiliary maps are
/// left out.
fn choose_referenced<'a>(model: &str, referenced: &[String], names: impl Iterator<Item = &'a str>) -> Option<&'a str>
{
    let wanted: Vec<String> = referenced.iter().map(|name| return name.to_ascii_lowercase()).filter(|name| return !is_palette(name) && !is_auxiliary(name)).collect();
    let mut best: Option<(&'a str, (usize, u8))> = None;
    for name in names
    {
        let lower = name.to_ascii_lowercase();
        if !wanted.contains(&lower)
        {
            continue;
        }
        // A glowing sheet or a decal sheet is for a model whose name says so, never the surface
        // of another model that merely shares its shader with it.
        if !allowed_reference(model, &lower)
        {
            continue;
        }
        let words = common_words(model, &lower);
        if words == 0
        {
            continue;
        }
        // A plain sheet before a LOD sheet, and a lower LOD only when it is all that is named.
        let key = (words, u8::from(!lower.contains("lod")));
        if best.is_none_or(|(_, held)| return key > held)
        {
            best = Some((name, key));
        }
    }
    return best.map(|(name, _)| return name);
}

/// A texture anywhere in the archive that shares at least two words with the model's name.
fn choose_anywhere<'a>(model: &str, names: impl Iterator<Item = &'a str>) -> Option<&'a str>
{
    let mut best: Option<(&'a str, (usize, u8))> = None;
    for name in names.filter(|name| return !is_palette(name))
    {
        let key = (common_words(model, &name.to_ascii_lowercase()), 255_u8.saturating_sub(rank(name)));
        if key.0 >= 2 && best.is_none_or(|(_, held)| return key > held)
        {
            best = Some((name, key));
        }
    }
    return best.map(|(name, _)| return name);
}

/// The texture of the district whose name shares the most words with the model's, the better
/// ranked one of the ties, or the first one met among equal ones.
fn choose_shared<'a>(model: &str, district: &str, names: impl Iterator<Item = &'a str>) -> Option<(&'a str, usize)>
{
    let mut best: Option<(&'a str, (usize, u8))> = None;
    for name in names.filter(|name| return !is_palette(name) && name.to_ascii_lowercase().starts_with(district))
    {
        let key = (shared(model, &name.to_ascii_lowercase()), 255_u8.saturating_sub(rank(name)));
        if best.is_none_or(|(_, held)| return key > held)
        {
            best = Some((name, key));
        }
    }
    return best.map(|(name, (words, _))| return (name, words));
}

/// How many words at the start the model's name and a texture's name have in common.
fn shared(model: &str, texture: &str) -> usize
{
    return model.split('_').zip(texture.split('_')).take_while(|(one, other)| return one == other).count();
}

/// How well a texture of a district suits a model whose name told nothing more: sheets named for
/// the far view and the ground first, then the rest.
fn rank(name: &str) -> u8
{
    let lower = name.to_ascii_lowercase();
    return if lower.contains("_lod") || lower.contains("_slod")
    {
        0
    }
    else if lower.contains("_ground")
    {
        1
    }
    else if lower.contains("_shell")
    {
        2
    }
    else if lower.contains("_detail") || lower.contains("_decal")
    {
        3
    }
    else
    {
        4
    };
}


/// The name of the texture a model of `model` is given among `names`, by the same rules as
/// [`best_texture`], before any pixels are read.
#[must_use]
pub fn best_texture_name<'a>(model: &str, names: &[&'a str]) -> Option<&'a str>
{
    return best_texture_name_for(model, &[], names);
}

/// The same as [`best_texture_name`], told the texture names the drawable itself points at:
/// one of those comes before anything the model's name alone would guess.
#[must_use]
pub fn best_texture_name_for<'a>(model: &str, referenced: &[String], names: &[&'a str]) -> Option<&'a str>
{
    let lower = model.to_ascii_lowercase();
    let find = |wanted: &str| return names.iter().find(|name| return name.eq_ignore_ascii_case(wanted)).copied();
    for candidate in [lower.clone(), format!("{lower}_s"), format!("{lower}_lod"), format!("{lower}_shell")]
    {
        if let Some(found) = find(&candidate)
        {
            return Some(found);
        }
    }
    if let Some(name) = choose_referenced(&lower, referenced, names.iter().copied())
    {
        return Some(name);
    }
    let district: String = lower.split('_').take(2).collect::<Vec<&str>>().join("_");
    if district.is_empty()
    {
        return None;
    }
    let sharing = choose_shared(&lower, &district, names.iter().copied());
    if let Some((name, words)) = sharing
        && words >= 3
    {
        return Some(name);
    }
    let of_material: [String; 4] = if lower.contains("emissive")
    {
        [format!("{district}_emissive_shell"), format!("{district}_emissive"), String::new(), String::new()]
    }
    else if lower.contains("ground") || lower.contains("decal")
    {
        [format!("{district}_ground_lod"), format!("{district}_ground_lod_s"), format!("{district}_ground"), String::new()]
    }
    else
    {
        [format!("{district}_superlod"), format!("{district}_superlod_s"), format!("{district}_lod"), format!("{district}_ground_lod")]
    };
    for wanted in of_material.iter().filter(|wanted| return !wanted.is_empty())
    {
        if let Some(found) = find(wanted)
        {
            return Some(found);
        }
    }
    if lower.contains("emissive") && let Some(found) = names.iter().find(|name| return name.to_ascii_lowercase().starts_with(&district) && name.to_ascii_lowercase().ends_with("_emissive_shell"))
    {
        return Some(found);
    }
    return sharing
        .map(|(name, _)| return name)
        .or_else(|| return choose_shared(&lower, &district, names.iter().copied()).map(|(name, _)| return name))
        .or_else(|| return choose_anywhere(&lower, names.iter().copied()));
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn texture(name: &str) -> WorldTexture
    {
        return WorldTexture { name: name.to_string(), width: 4, height: 4, rgba: vec![0; 64], dictionary: 0, block: 0, packed: vec![0; 8], form: super::super::world_textures::BlockForm::Bc1 };
    }

    #[test]
    fn a_model_takes_the_texture_that_names_it_or_its_districts_material()
    {
        let owned = [
            texture("hw1_01_superlod"),
            texture("hw1_01_ground_lod"),
            texture("hw1_01_emissive_shell"),
            texture("hw1_01_wall_lod_001"),
            texture("cs_forest_01_lod"),
            texture("hw1_02_ground_lod"),
            texture("other"),
        ];
        let textures: Vec<&WorldTexture> = owned.iter().collect();
        let name = |model: &str| return best_texture(model, &textures).map(|texture| return texture.name.as_str());
        assert_eq!(name("hw1_01_superlod"), Some("hw1_01_superlod"), "the exact name first");
        assert_eq!(name("hw1_01_emissive_a"), Some("hw1_01_emissive_shell"), "an emissive model takes the emissive shell");
        assert_eq!(name("hw1_01_decalsa"), Some("hw1_01_ground_lod"), "a decal takes the ground");
        let with_palette = [texture("hw1_01_decalsa_pal"), texture("hw1_01_ground_lod")];
        let palette_textures: Vec<&WorldTexture> = with_palette.iter().collect();
        assert_eq!(best_texture("hw1_01_decalsa", &palette_textures).map(|texture| return texture.name.as_str()), Some("hw1_01_ground_lod"), "a palette strip is never a surface");
        assert_eq!(name("hw1_01_props_combo06_dslod"), Some("hw1_01_superlod"), "another LOD takes the district's sheet");
        assert_eq!(name("hw1_01_wall_001"), Some("hw1_01_wall_lod_001"), "a model with a word of its own takes the texture sharing it");
        assert_eq!(name("zz_forest_01"), Some("cs_forest_01_lod"), "a model of another district takes a texture sharing its words");
        assert_eq!(name("zz9_99_thing"), None, "nothing of another district is taken");
        let named = [texture("hw1_01_ground_lod"), texture("hw1_1_decal2_combi"), texture("os_rnbj_bvwalloverlay_0002_lod"), texture("hw1_1_decal2_combi_n"), texture("hw1_01_decalsa_pal")];
        let named_refs: Vec<&WorldTexture> = named.iter().collect();
        let pointed = vec!["hw1_1_decal2_combi".to_string(), "hw1_1_decal2_combi_n".to_string(), "hw1_01_decalsa_pal".to_string(), "os_rnbj_bvwalloverlay_0002".to_string()];
        assert_eq!(best_texture_for("hw1_01_decalsa", &pointed, &named_refs).map(|texture| return texture.name.as_str()), Some("hw1_1_decal2_combi"), "a texture the drawable points at stands before the district's guess");
        let none: [&WorldTexture; 0] = [];
        assert!(best_texture("hw1_01_emissive_a", &none).is_none());
    }
}

/// The texture chosen for each mesh of a drawable, in mesh order: one of the names the mesh's
/// own material points at that `names` holds, before the one the model's name alone would
/// guess. A mesh whose material names no texture the scan holds gets the model's texture.
#[must_use]
pub fn mesh_texture_names_for<'a>(model: &str, drawable: &Drawable, names: &[&'a str]) -> Vec<Option<&'a str>>
{
    let lower = model.to_ascii_lowercase();
    let model_choice = best_texture_name_for(model, &drawable.textures, names);
    return drawable
        .meshes
        .iter()
        .map(|mesh| {
            // A material that names its diffuse sheet leaves no room for a guess.
            let from_diffuse = mesh
                .diffuse
                .as_deref()
                .filter(|name| return allowed_reference(&lower, &name.to_ascii_lowercase()))
                .and_then(|name| return names.iter().find(|other| return other.eq_ignore_ascii_case(name)).copied());
            return from_diffuse.or_else(|| return choose_referenced(&lower, &mesh.textures, names.iter().copied())).or(model_choice);
        })
        .collect();
}

/// Whether a texture reference of a model may stand for its surface: palettes and auxiliary
/// maps never do, and a glowing or decal sheet only when the model's name says so.
fn allowed_reference(model: &str, texture: &str) -> bool
{
    if is_palette(texture) || is_auxiliary(texture)
    {
        return false;
    }
    return !((texture.contains("emissive") && !model.contains("emissive")) || (texture.contains("decal") && !model.contains("decal")));
}

/// What the world's view is told of the light on a corner: like the game's own daylight, which is
/// darker than white so that the textures do not burn out under the sun and the sky together.
const LIGHT: u8 = 222;

/// The shape of a drawable for the world's view: its meshes' corners and triangles, every
/// corner with the whole light on it and every triangle on the surface of its mesh's texture.
/// `texture` is one texture name for the whole drawable, or one name for each mesh set apart
/// by commas, as the package's module chose them.
#[must_use]
pub fn shape_of(drawable: &Drawable, texture: &str) -> Shape
{
    let names: Vec<&str> = texture.split(',').collect();
    let fallback = names.iter().find(|name| return !name.is_empty()).copied().unwrap_or("");
    let mut shape = Shape::default();
    let finite = |corner: &&super::drawables::DrawableCorner| return corner.place.iter().chain(&corner.texture).all(|part| return part.is_finite());
    for (index, mesh) in drawable.meshes.iter().enumerate()
    {
        let wanted = names.get(index).filter(|name| return !name.is_empty()).copied().unwrap_or(fallback);
        let surface = match shape.surfaces.iter().position(|held| return held.texture == wanted)
        {
            Some(found) => found,
            None =>
            {
                shape.surfaces.push(Surface { texture: wanted.to_string(), color: [u8::MAX; 4], is_solid: true });
                shape.surfaces.len().saturating_sub(1)
            }
        };
        let surface = u32::try_from(surface).unwrap_or(u32::MAX);
        // A corner that is no number leaves out its triangles: the world view takes only numbers.
        let first = u32::try_from(shape.places.len()).unwrap_or(u32::MAX);
        let mut kept: Vec<Option<u32>> = Vec::with_capacity(mesh.corners.len());
        for corner in &mesh.corners
        {
            if finite(&corner)
            {
                let number = u32::try_from(shape.places.len()).unwrap_or(u32::MAX);
                shape.places.push(corner.place);
                shape.on_texture.push(corner.texture);
                shape.light.push([LIGHT; 4]);
                kept.push(Some(number));
            }
            else
            {
                kept.push(None);
            }
        }
        let _ = first;
        for triangle in &mesh.triangles
        {
            let mapped = triangle.map(|more| return kept.get(usize::from(more)).copied().flatten());
            if let [Some(one), Some(two), Some(three)] = mapped
            {
                shape.faces.push(Face { corners: [one, two, three], surface });
            }
        }
    }
    return shape;
}

/// The texture as the world's view takes it: the blocks of its largest level.
#[must_use]
pub fn packed_texture(texture: &WorldTexture) -> PackedTexture
{
    let form = match texture.form
    {
        BlockForm::Bc1 => PixelForm::Dxt1,
        BlockForm::Bc3 => PixelForm::Dxt5,
    };
    return PackedTexture { name: texture.name.clone(), width: texture.width, height: texture.height, form, is_open: texture.form == BlockForm::Bc3, sizes: vec![texture.packed.clone()] };
}

#[cfg(test)]
mod shape_tests
{
    use super::*;
    use super::super::drawables::DrawableCorner;

    #[test]
    fn a_drawable_becomes_a_shape_and_a_texture_a_packed_texture()
    {
        let drawable = Drawable {
            name: "prop".to_string(),
            textures: Vec::new(),
            meshes: vec![super::super::drawables::DrawableMesh {
                textures: Vec::new(),
                diffuse: None,
                corners: vec![DrawableCorner { place: [0.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], texture: [0.0, 1.0] }, DrawableCorner { place: [1.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], texture: [1.0, 1.0] }, DrawableCorner { place: [0.0, 1.0, 0.0], normal: [0.0, 0.0, 1.0], texture: [0.0, 0.0] }],
                triangles: vec![[0, 1, 2]],
            }],
        };
        let shape = shape_of(&drawable, "prop_tex");
        assert_eq!(shape.places.len(), 3);
        assert_eq!(shape.on_texture[1], [1.0, 1.0]);
        assert_eq!(shape.faces, [Face { corners: [0, 1, 2], surface: 0 }]);
        let two = Drawable {
            name: "prop".to_string(),
            textures: Vec::new(),
            meshes: vec![
                super::super::drawables::DrawableMesh { textures: vec!["prop_b".to_string()], diffuse: Some("prop_a".to_string()), corners: drawable.meshes[0].corners.clone(), triangles: vec![[0, 1, 2]] },
                super::super::drawables::DrawableMesh { textures: vec!["prop_b".to_string()], diffuse: None, corners: drawable.meshes[0].corners.clone(), triangles: vec![[0, 1, 2]] },
            ],
        };
        let both = shape_of(&two, "prop_a,prop_b");
        assert_eq!(both.surfaces.iter().map(|surface| return surface.texture.as_str()).collect::<Vec<_>>(), ["prop_a", "prop_b"]);
        assert_eq!(both.faces.iter().map(|face| return face.surface).collect::<Vec<_>>(), [0, 1], "each mesh keeps its own surface");
        let known = ["prop_a", "prop_b", "other"];
        assert_eq!(mesh_texture_names_for("prop", &two, &known), [Some("prop_a"), Some("prop_b")], "each mesh takes the diffuse sheet its material names, else a referenced one");
        assert_eq!(both.surfaces[0].texture, "prop_a");
        let texture = WorldTexture { name: "prop_tex".to_string(), width: 4, height: 4, rgba: vec![0; 64], dictionary: 0, block: 0, packed: vec![1; 8], form: BlockForm::Bc3 };
        let packed = packed_texture(&texture);
        assert_eq!((packed.form, packed.is_open, packed.sizes.len()), (PixelForm::Dxt5, true, 1));
        assert_eq!(packed.sizes[0], [1; 8]);
    }
}
