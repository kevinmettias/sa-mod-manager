//! A shape as the graphics card takes it: its corners one after the other, and its triangles
//! sorted by how they are drawn and by the page their texture lies on.

use std::collections::{BTreeMap, HashMap};

use sa_mod_manager_world_scene::{Face, Shape};

use crate::camera::{across, along, minus, plus, straight};
use crate::shelf_of_pages::Slot;
use crate::textures::Clear;

/// A place, a place on the texture, a colour, an upright and a layer.
pub(crate) const CORNER_BYTES: usize = 32;

/// Triangles that meet at a corner look like one bent surface there, unless the angle
/// between them is larger than some 45 degrees.
const SMOOTH: f32 = 0.7;

/// The light the game's makers painted onto the corners is this much of the whole, as in the
/// satellite view.
const PAINTED: [f32; 2] = [0.42, 0.66];

/// How much is seen through a triangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Cover
{
    /// Nothing.
    Solid,
    /// Its texture has holes, as leaves and fences have.
    Holed,
    /// Solid texture blended by vertex weights over its base surface.
    /// Keep the surface order ahead of texture-page batching.
    Layer(u32),
    /// It is thin like glass, or fades out.
    Thin,
}

/// Triangles that are drawn together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Part
{
    pub(crate) cover: Cover,
    pub(crate) page: u32,
    /// The first of its numbers of corners, and how many there are.
    pub(crate) first: u32,
    pub(crate) count: u32,
}

/// What one surface of a shape has on it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Skin
{
    pub(crate) slot: Slot,
    pub(crate) clear: Clear,
}

#[derive(Debug, Default)]
pub(crate) struct Mesh
{
    pub(crate) corners: Vec<u8>,
    pub(crate) numbers: Vec<u32>,
    pub(crate) parts: Vec<Part>,
}

/// A triangle with its places and the way it looks.
struct Side<'a>
{
    face: &'a Face,
    places: [[f32; 3]; 3],
    upright: [f32; 3],
}

impl Mesh
{
    /// `skins` has one for each surface of the shape.
    pub(crate) fn of(shape: &Shape, skins: &[Skin]) -> Self
    {
        let mut together: HashMap<[i32; 3], [f32; 3]> = HashMap::new();
        let mut sorted: BTreeMap<(Cover, u32), Vec<Side<'_>>> = BTreeMap::new();
        for face in &shape.faces
        {
            let Some(places) = places_of(shape, face) else
            {
                continue;
            };
            // As long as twice the area, so a large triangle counts more.
            let slope = across(minus(places[1], places[0]), minus(places[2], places[0]));
            let Some((upright, skin)) = straight(slope).zip(at(skins, face.surface)) else
            {
                continue;
            };
            for place in places
            {
                let sum = together.entry(near(place)).or_default();
                *sum = plus(*sum, slope, 1.0);
            }
            sorted.entry((cover_of(shape, face, skin), skin.slot.page)).or_default().push(Side { face, places, upright });
        }
        let mut mesh = Self::default();
        let mut count: u32 = 0;
        for ((cover, page), sides) in sorted
        {
            let first = u32::try_from(mesh.numbers.len()).unwrap_or(u32::MAX);
            // A corner that several triangles share is there once, where they look alike.
            let mut shared: HashMap<(u32, u32, bool), u32> = HashMap::new();
            for side in &sides
            {
                for (corner, place) in side.face.corners.iter().zip(side.places)
                {
                    let smooth = together.get(&near(place)).copied().and_then(straight).filter(|smooth| return along(*smooth, side.upright) > SMOOTH);
                    let key = (*corner, side.face.surface, smooth.is_some());
                    if let Some(number) = shared.get(&key)
                    {
                        mesh.numbers.push(*number);
                        continue;
                    }
                    let Some(skin) = at(skins, side.face.surface) else
                    {
                        continue;
                    };
                    mesh.push(shape, (side.face, *corner), (place, smooth), skin.slot.layer);
                    mesh.numbers.push(count);
                    shared.insert(key, count);
                    count = count.saturating_add(1);
                }
            }
            let count = u32::try_from(mesh.numbers.len()).unwrap_or(u32::MAX).saturating_sub(first);
            mesh.parts.push(Part { cover, page, first, count });
        }
        return mesh;
    }

    fn push(&mut self, shape: &Shape, (face, corner): (&Face, u32), (place, upright): ([f32; 3], Option<[f32; 3]>), layer: u32)
    {
        let tint = at(&shape.surfaces, face.surface).map_or([u8::MAX; 4], |surface| return surface.color);
        let light = at(&shape.light, corner).unwrap_or([u8::MAX; 4]);
        let on_texture = at(&shape.on_texture, corner).unwrap_or_default();
        self.corners.extend(place.iter().chain(&on_texture).flat_map(|number| return number.to_le_bytes()));
        self.corners.extend(painted(light, tint));
        // Without an upright the triangle is flat, and its own slope says how it looks.
        // cast: allow a direction is at most one long
        self.corners.extend(upright.unwrap_or_default().map(|number| return (number * 127.0).round() as i8).iter().flat_map(|number| return number.to_le_bytes()));
        self.corners.push(0);
        self.corners.extend(layer.to_le_bytes());
    }
}

/// The colour of a corner in the light that is painted on it.
fn painted([red, green, blue, solid]: [u8; 4], [own_red, own_green, own_blue, own_solid]: [u8; 4]) -> [u8; 4]
{
    let part = |light: u8, own: u8| {
        let light = (PAINTED[0] + PAINTED[1] * f32::from(light) / 255.0).min(1.0);
        // cast: allow a part of a brightness is a brightness
        return (light * f32::from(own)).round() as u8;
    };
    let solid = u8::try_from(u16::from(solid).saturating_mul(u16::from(own_solid)) / 255).unwrap_or(u8::MAX);
    return [part(red, own_red), part(green, own_green), part(blue, own_blue), solid];
}

pub(crate) fn places_of(shape: &Shape, face: &Face) -> Option<[[f32; 3]; 3]>
{
    let [first, second, third] = face.corners.map(|corner| return at(&shape.places, corner));
    return Some([first?, second?, third?]);
}

pub(crate) fn cover_of(shape: &Shape, face: &Face, skin: Skin) -> Cover
{
    let is_thin = at(&shape.surfaces, face.surface).is_some_and(|surface| return surface.color[3] < u8::MAX)
        || face.corners.iter().any(|corner| return at(&shape.light, *corner).is_some_and(|light| return light[3] < u8::MAX));
    let is_solid = at(&shape.surfaces, face.surface).is_some_and(|surface| return surface.is_solid);
    return match skin.clear
    {
        _ if is_thin && is_solid => Cover::Layer(face.surface),
        Clear::Softly if !is_solid => Cover::Thin,
        _ if is_thin => Cover::Thin,
        Clear::InHoles if !is_solid => Cover::Holed,
        _ => Cover::Solid,
    };
}

pub(crate) fn at<T: Clone>(list: &[T], number: u32) -> Option<T>
{
    return list.get(usize::try_from(number).ok()?).cloned();
}

/// Places less than a centimetre apart are one corner.
fn near(place: [f32; 3]) -> [i32; 3]
{
    // cast: allow a shape reaches some hundred metres, and a number too large stays the largest
    return place.map(|number| return (number * 100.0).round() as i32);
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use sa_mod_manager_world_scene::Surface;

    /// Two squares that meet at an edge: the second one leans by `up`.
    fn fold(up: f32) -> Shape
    {
        let places = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0], [2.0, 0.0, up], [2.0, 1.0, up]];
        let face = |corners: [u32; 3], surface: u32| return Face { corners, surface };
        return Shape {
            on_texture: vec![[0.0; 2]; 6],
            light: vec![[255; 4]; 6],
            surfaces: vec![Surface { texture: String::new(), color: [255; 4], is_solid: false }; 2],
            faces: vec![face([0, 1, 2], 0), face([0, 2, 3], 0), face([1, 4, 5], 1), face([1, 5, 2], 1)],
            places,
            textures: Vec::new(),
        };
    }

    fn skin(page: u32, is_open: bool) -> Skin
    {
        return Skin { slot: Slot { page, layer: 3 }, clear: if is_open { Clear::InHoles } else { Clear::Nowhere } };
    }

    #[test]
    fn triangles_are_sorted_by_how_they_are_drawn_and_by_their_page()
    {
        let mesh = Mesh::of(&fold(0.0), &[skin(5, true), skin(2, false)]);
        let part = |cover: Cover, page: u32, first: u32| return Part { cover, page, first, count: 6 };
        assert_eq!(mesh.parts, [part(Cover::Solid, 2, 0), part(Cover::Holed, 5, 6)]);
        assert_eq!(mesh.numbers.len(), 12);
        assert_eq!(mesh.corners.len(), 8 * CORNER_BYTES, "corners of one square are shared, those of two surfaces are not");
        assert_eq!(mesh.corners[28..32], [3, 0, 0, 0], "the layer comes last");
    }

    #[test]
    fn a_sharp_edge_stays_sharp()
    {
        let upright = |mesh: &Mesh| return mesh.corners.chunks(CORNER_BYTES).map(|corner| return corner[26].cast_signed()).collect::<Vec<_>>();
        let flat = Mesh::of(&fold(0.0), &[skin(0, false); 2]);
        assert!(upright(&flat).iter().all(|up| return *up == 127));
        let steep = Mesh::of(&fold(4.0), &[skin(0, false); 2]);
        assert_eq!(upright(&steep).iter().filter(|up| return **up == 0).count(), 2, "the flat square does not bend with the larger one beside it");
        assert_eq!(upright(&steep).len(), 8, "each square has its own corners, and its triangles share them");
    }

    #[test]
    fn ground_weights_take_precedence_over_texture_holes_and_page_order()
    {
        let mut shape = fold(0.0);
        for surface in &mut shape.surfaces
        {
            surface.is_solid = true;
        }
        for color in &mut shape.light
        {
            color[3] = 120;
        }
        let mesh = Mesh::of(&shape, &[skin(5, true), skin(2, false)]);
        assert_eq!(mesh.parts.iter().map(|part| return part.cover).collect::<Vec<_>>(), [Cover::Layer(0), Cover::Layer(1)]);
    }

    #[test]
    fn what_is_painted_to_fade_is_thin()
    {
        let mut shape = fold(0.0);
        shape.light[4] = [255, 255, 255, 10];
        let mesh = Mesh::of(&shape, &[skin(0, false); 2]);
        assert_eq!(mesh.parts.iter().map(|part| return (part.cover, part.count)).collect::<Vec<_>>(), [(Cover::Solid, 9), (Cover::Thin, 3)].map(|(cover, count)| return (cover, count)));
    }
}
