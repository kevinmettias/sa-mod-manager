//! The shape of a drawable as the world's view takes it, and which texture each part of it
//! wears: the one its own material names, or for a material that names none, one that the
//! model's name leads to.

use sa_mod_manager_world_scene::{Face, PackedTexture, Shape, Surface};

use super::drawables::{Drawable, DrawableCorner, own_dictionaries};
use super::survey::PartLook;
use super::world_textures::embedded_textures;

/// The rounds in which decals and water are drawn.
const DECAL: u8 = 2;
const WATER: u8 = 6;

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


/// The name of the texture a model of `model` is given among `names`.
///
/// # Rules
///
/// - A texture with exactly the model's name first, then the same name with `_s` or `_lod`.
/// - One of those the drawable itself points at, which are `referenced`.
/// - A model whose name says `emissive` takes `<district>_emissive_shell`.
/// - One that says `ground` or `decal` takes `<district>_ground_lod`, `<district>_ground_lod_s` or
///   `<district>_ground`.
/// - Anything else of the district takes `<district>_superlod`, `<district>_lod` or any texture
///   whose name begins with the district's.
///
/// The district is the first two parts of the model's name between underscores (`hw1_01`).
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

/// The texture chosen for each part of a model, in their order: the one its material names as
/// its picture, or for a material without one another that it names, or what the model's name
/// leads to. `names` are in small letters, as are those of the parts. A picture that is not
/// among them is `None`: the model can bring it itself, and a decal must not borrow another.
#[must_use]
pub fn part_textures<'a>(model: &str, parts: &[PartLook], names: &[&'a str]) -> Vec<Option<&'a str>>
{
    let mut referenced: Vec<String> = Vec::new();
    for name in parts.iter().flat_map(|part| return part.diffuse.iter().chain(&part.textures)).filter(|name| return *name != model)
    {
        if !referenced.contains(name)
        {
            referenced.push(name.clone());
        }
    }
    let by_name = best_texture_name_for(model, &referenced, names);
    return parts
        .iter()
        .map(|part| {
            if part.round == WATER
            {
                return None;
            }
            if let Some(diffuse) = part.diffuse.as_deref()
            {
                return names.iter().find(|name| return **name == diffuse).copied();
            }
            let referenced = choose_referenced(model, &part.textures, names.iter().copied());
            return if part.round == DECAL { referenced } else { referenced.or(by_name) };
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

/// The shape of the drawable that begins at `inner` of an unpacked resource, with the diffuse
/// textures that it brings itself. `names` are the textures of its parts, set apart by commas,
/// `masks` the maps that say how its ground is mixed, and triangles smaller than `least` are
/// left out.
#[must_use]
pub fn shape_with_masks(bytes: &[u8], inner: usize, (names, masks): (&str, &[PackedTexture]), least: f32) -> Option<Shape>
{
    let drawable = super::drawables::with_masks(bytes, inner, masks)?;
    let mut sheets: Vec<&str> = names.split(',').collect();
    let missing = |name: &str| return drawable.meshes.iter().enumerate().any(|(index, mesh)| {
        return mesh.diffuse.as_ref().is_some_and(|diffuse| return diffuse.eq_ignore_ascii_case(name))
            && !sheets.get(index).is_some_and(|sheet| return sheet.eq_ignore_ascii_case(name));
    });
    let local = own_dictionaries(bytes, inner).and_then(|dictionaries| return embedded_textures(bytes, &dictionaries, &missing));
    let Some(textures) = local else
    {
        return Some(shape_of(&drawable, names, least));
    };
    sheets.resize(drawable.meshes.len(), "");
    for (mesh, sheet) in drawable.meshes.iter().zip(&mut sheets)
    {
        if let Some(diffuse) = &mesh.diffuse
            && let Some(local) = textures.iter().find(|texture| return texture.name.eq_ignore_ascii_case(diffuse))
        {
            *sheet = &local.name;
        }
    }
    let mut shape = shape_of(&drawable, &sheets.join(","), least);
    shape.textures = textures;
    return Some(shape);
}

/// The shape of a drawable for the world's view: its meshes' corners and triangles, every
/// corner with its baked light and every triangle on the surface of its mesh's texture.
/// `texture` is one texture name for the whole drawable, or one name for each mesh set apart
/// by commas, as the package's module chose them.
fn shape_of(drawable: &Drawable, texture: &str, least: f32) -> Shape
{
    let names: Vec<&str> = texture.split(',').collect();
    let fallback = if names.len() == 1 { texture } else { "" };
    let mut shape = Shape::default();
    let finite = |corner: &&DrawableCorner| return corner.place.iter().chain(&corner.texture).all(|part| return part.is_finite());
    for (index, mesh) in drawable.meshes.iter().enumerate()
    {
        let wanted = names.get(index).copied().unwrap_or(fallback);
        // Water is drawn in its own pass. An unresolved decal must never
        // turn an arbitrary neighbouring texture into an opaque overlay.
        if mesh.triangles.is_empty() || mesh.render_bucket == 6 || (wanted.is_empty() && mesh.render_bucket == 2)
        {
            continue;
        }
        let is_solid = mesh.terrain || !matches!(mesh.render_bucket, 1..=3);
        // The same grass can be the base of one patch and the last layer
        // of the next. Reusing its earlier surface would reorder the blend.
        let surface = match shape.surfaces.iter().position(|held| return !mesh.terrain && held.texture == wanted && held.is_solid == is_solid)
        {
            Some(found) => found,
            None =>
            {
                shape.surfaces.push(Surface { texture: wanted.to_string(), color: [u8::MAX; 4], is_solid });
                shape.surfaces.len().saturating_sub(1)
            }
        };
        let surface = u32::try_from(surface).unwrap_or(u32::MAX);
        let mut numbers: Vec<Option<u32>> = vec![None; mesh.corners.len()];
        for triangle in &mesh.triangles
        {
            let corners = triangle.map(|corner| return mesh.corners.get(usize::from(corner)).filter(finite));
            let [Some(one), Some(two), Some(three)] = corners else
            {
                // The world's view takes only numbers.
                continue;
            };
            if is_smaller([one.place, two.place, three.place], least)
            {
                continue;
            }
            // A corner is written when the first of its triangles is, and then once.
            let mut number = |corner: u16, of: &DrawableCorner| {
                let slot = numbers.get_mut(usize::from(corner))?;
                if slot.is_none()
                {
                    *slot = Some(u32::try_from(shape.places.len()).ok()?);
                    shape.places.push(of.place);
                    shape.on_texture.push(of.texture);
                    // Decals and terrain overlays use vertex alpha. The terrain
                    // base stays opaque for the depth and height passes.
                    let alpha = if mesh.render_bucket == DECAL { of.alpha } else { u8::MAX };
                    // Some cutouts and decals repurpose the colour for wind or tint.
                    let light = if mesh.terrain || mesh.render_bucket == 0 { of.ambient.min(LIGHT) } else { LIGHT };
                    shape.light.push([light, light, light, alpha]);
                }
                return *slot;
            };
            let [a, b, c] = *triangle;
            if let (Some(a), Some(b), Some(c)) = (number(a, one), number(b, two), number(c, three))
            {
                shape.faces.push(Face { corners: [a, b, c], surface });
            }
        }
    }
    return shape;
}

/// Whether a triangle reaches less far than `least` from one corner of the box around it to
/// the other.
fn is_smaller([one, two, three]: [[f32; 3]; 3], least: f32) -> bool
{
    let mut sum = 0.0;
    for ((a, b), c) in one.into_iter().zip(two).zip(three)
    {
        let long = a.max(b).max(c) - a.min(b).min(c);
        sum += long * long;
    }
    return sum < least * least;
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    #[test]
    fn a_model_takes_the_texture_that_names_it_or_its_districts_material()
    {
        let textures = ["hw1_01_superlod", "hw1_01_ground_lod", "hw1_01_emissive_shell", "hw1_01_wall_lod_001", "cs_forest_01_lod", "hw1_02_ground_lod", "other"];
        let name = |model: &str| return best_texture_name_for(model, &[], &textures);
        assert_eq!(name("hw1_01_superlod"), Some("hw1_01_superlod"), "the exact name first");
        assert_eq!(name("hw1_01_emissive_a"), Some("hw1_01_emissive_shell"), "an emissive model takes the emissive shell");
        assert_eq!(name("hw1_01_decalsa"), Some("hw1_01_ground_lod"), "a decal takes the ground");
        assert_eq!(best_texture_name_for("hw1_01_decalsa", &[], &["hw1_01_decalsa_pal", "hw1_01_ground_lod"]), Some("hw1_01_ground_lod"), "a palette strip is never a surface");
        assert_eq!(name("hw1_01_props_combo06_dslod"), Some("hw1_01_superlod"), "another LOD takes the district's sheet");
        assert_eq!(name("hw1_01_wall_001"), Some("hw1_01_wall_lod_001"), "a model with a word of its own takes the texture sharing it");
        assert_eq!(name("zz_forest_01"), Some("cs_forest_01_lod"), "a model of another district takes a texture sharing its words");
        assert_eq!(name("zz9_99_thing"), None, "nothing of another district is taken");
        let named = ["hw1_01_ground_lod", "hw1_1_decal2_combi", "os_rnbj_bvwalloverlay_0002_lod", "hw1_1_decal2_combi_n", "hw1_01_decalsa_pal"];
        let pointed = ["hw1_1_decal2_combi", "hw1_1_decal2_combi_n", "hw1_01_decalsa_pal", "os_rnbj_bvwalloverlay_0002"].map(str::to_string);
        assert_eq!(best_texture_name_for("hw1_01_decalsa", &pointed, &named), Some("hw1_1_decal2_combi"), "a texture the drawable points at stands before the district's guess");
        assert_eq!(best_texture_name_for("hw1_01_emissive_a", &[], &[]), None);
    }

    #[test]
    fn a_drawable_becomes_a_shape()
    {
        let looks = |drawable: &Drawable| return drawable.meshes.iter().map(|mesh| return PartLook { diffuse: mesh.diffuse.clone(), textures: mesh.textures.clone(), round: mesh.render_bucket }).collect::<Vec<_>>();
        let drawable = Drawable {
            name: "prop".to_string(),
            meshes: vec![super::super::drawables::DrawableMesh {
                terrain: false,
                textures: Vec::new(),
                render_bucket: 0,
                diffuse: None,
                corners: vec![DrawableCorner { ambient: 255, alpha: 87, place: [0.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], texture: [0.0, 1.0] }, DrawableCorner { ambient: 255, alpha: 255, place: [1.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], texture: [1.0, 1.0] }, DrawableCorner { ambient: 255, alpha: 255, place: [0.0, 1.0, 0.0], normal: [0.0, 0.0, 1.0], texture: [0.0, 0.0] }],
                triangles: vec![[0, 1, 2]],
            }],
            ..Drawable::default()
        };
        let shape = shape_of(&drawable, "prop_tex", 0.0);
        assert_eq!(shape.places.len(), 3);
        assert_eq!(shape.on_texture[1], [1.0, 1.0]);
        assert_eq!(shape.faces, [Face { corners: [0, 1, 2], surface: 0 }]);
        let from_afar = shape_of(&drawable, "prop_tex", 1.5);
        assert!(from_afar.faces.is_empty() && from_afar.places.is_empty(), "it is too small to be made out");
        assert_eq!(shape_of(&drawable, "prop_tex", 1.4), shape);
        let two = Drawable {
            name: "prop".to_string(),
            meshes: vec![
                super::super::drawables::DrawableMesh { terrain: false, render_bucket: 0, textures: vec!["prop_b".to_string()], diffuse: Some("prop_a".to_string()), corners: drawable.meshes[0].corners.clone(), triangles: vec![[0, 1, 2]] },
                super::super::drawables::DrawableMesh { terrain: false, render_bucket: 2, textures: vec!["prop_b".to_string()], diffuse: None, corners: drawable.meshes[0].corners.clone(), triangles: vec![[0, 1, 2]] },
            ],
            ..Drawable::default()
        };
        let shared = shape_of(&two, "prop_a,prop_a", 0.0);
        assert_eq!(shared.surfaces.len(), 2, "one sheet can be used for ground and decals");
        assert!(shared.surfaces[0].is_solid && !shared.surfaces[1].is_solid);
        assert_eq!(shared.light[0][3], 255, "ground stays solid");
        assert_eq!(shared.light[3][3], 87, "decal takes vertex alpha");
        let both = shape_of(&two, "prop_a,prop_b", 0.0);
        assert_eq!(both.surfaces.iter().map(|surface| return surface.texture.as_str()).collect::<Vec<_>>(), ["prop_a", "prop_b"]);
        assert_eq!(both.faces.iter().map(|face| return face.surface).collect::<Vec<_>>(), [0, 1], "each mesh keeps its own surface");
        let known = ["prop_a", "prop_b", "other"];
        assert_eq!(part_textures("prop", &looks(&two), &known), [Some("prop_a"), Some("prop_b")], "each mesh takes the diffuse sheet its material names, else a referenced one");
        assert_eq!(both.surfaces[0].texture, "prop_a");
        let mut patches = drawable.clone();
        patches.meshes[0].terrain = true;
        patches.meshes[0].corners[0].ambient = 53;
        patches.meshes.push(patches.meshes[0].clone());
        let ground = shape_of(&patches, "grass,grass", 0.0);
        assert_eq!(ground.surfaces.len(), 2);
        assert_eq!(ground.light[0], [53, 53, 53, 255]);

        let mut road = two.clone();
        road.meshes[0].diffuse = Some("taxiway2".into());
        road.meshes[1].diffuse = Some("asphalt_decal".into());
        let names = ["prop", "taxiway2", "asphalt_decal"];
        assert_eq!(part_textures("prop", &looks(&road), &names), [Some("taxiway2"), Some("asphalt_decal")]);
        assert_eq!(part_textures("prop", &looks(&road), &["prop"]), [None, None]);
        assert_eq!(shape_of(&road, "taxiway2,", 0.0).faces.len(), 1, "a missing decal cannot borrow the road");
        road.meshes[1].render_bucket = 6;
        assert_eq!(shape_of(&road, "taxiway2,fog", 0.0).faces.len(), 1, "water has its own pass");
    }
}
