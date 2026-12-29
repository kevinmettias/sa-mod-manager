//! A shape with its textures on it, ready to be painted.

use std::collections::HashMap;
use std::sync::Arc;

use sa_mod_manager_world_scene::Shape;

use crate::light::painted;
use crate::skin::Skin;

/// What one surface of a shape looks like.
#[derive(Clone, Debug)]
pub struct Look
{
    pub skin: Option<Arc<Skin>>,
    pub color: [u8; 4],
}

/// One corner of a triangle, all that is painted from it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Corner
{
    pub(crate) place: [f32; 3],
    pub(crate) on_texture: [f32; 2],
    pub(crate) light: [u8; 4],
    /// Which way the surface looks there, always upwards.
    pub(crate) upright: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Side
{
    pub(crate) corners: [Corner; 3],
    pub(crate) look: usize,
    /// Something behind it can be seen through it.
    pub(crate) is_open: bool,
}

#[derive(Debug, Default)]
pub struct Solid
{
    pub(crate) sides: Vec<Side>,
    pub(crate) looks: Vec<Look>,
}

/// Triangles that meet at a corner look like one bent surface there, unless the angle
/// between them is larger than some 45 degrees.
const SMOOTH: f32 = 0.7;

impl Solid
{
    /// Put the textures on a shape. `looks` has one for each of its surfaces.
    #[must_use]
    pub fn new(shape: &Shape, looks: Vec<Look>) -> Self
    {
        let mut together: HashMap<[i32; 3], [f32; 3]> = HashMap::new();
        let flat: Vec<Option<([[f32; 3]; 3], [f32; 3])>> = shape
            .faces
            .iter()
            .map(|face| {
                let [first, second, third] = face.corners.map(|corner| return at(&shape.places, corner));
                let places = [first?, second?, third?];
                let upright = upright(places);
                for place in places
                {
                    let sum = together.entry(near(place)).or_default();
                    *sum = added(*sum, upright);
                }
                return Some((places, upright));
            })
            .collect();
        let sides = shape.faces.iter().zip(flat).filter_map(|(face, flat)| {
            let (places, own) = flat?;
            let own = straight(own)?;
            let look = usize::try_from(face.surface).ok()?;
            let looks = looks.get(look)?;
            let corner = |number: u32, place: [f32; 3]| {
                let smooth = together.get(&near(place)).copied().and_then(straight).filter(|smooth| return along(*smooth, own) > SMOOTH);
                return Some(Corner {
                    place,
                    on_texture: at(&shape.on_texture, number)?,
                    light: painted(at(&shape.light, number)?),
                    upright: smooth.unwrap_or(own),
                });
            };
            let ([a, b, c], [p, q, r]) = (face.corners, places);
            let corners = [corner(a, p)?, corner(b, q)?, corner(c, r)?];
            let is_open = looks.color[3] < u8::MAX
                || looks.skin.as_ref().is_some_and(|skin| return skin.is_open())
                || corners.iter().any(|corner| return corner.light[3] < u8::MAX);
            return Some(Side { corners, look, is_open });
        });
        let sides = sides.collect();
        return Self { sides, looks };
    }

    /// How many bytes it takes without its textures, which it may share with others.
    #[must_use]
    pub fn weight(&self) -> usize
    {
        return self.sides.len().saturating_mul(size_of::<Side>());
    }

    /// The textures on it.
    pub fn skins(&self) -> impl Iterator<Item = &Arc<Skin>>
    {
        return self.looks.iter().filter_map(|look| return look.skin.as_ref());
    }
}

fn at<T: Copy>(list: &[T], number: u32) -> Option<T>
{
    return list.get(usize::try_from(number).ok()?).copied();
}

/// Places less than a centimetre apart are one corner.
fn near(place: [f32; 3]) -> [i32; 3]
{
    // cast: allow a shape reaches some hundred metres, and a number too large stays the largest
    return place.map(|number| return (number * 100.0).round() as i32);
}

/// Which way a triangle looks, upwards, as long as twice the area it covers.
fn upright([first, second, third]: [[f32; 3]; 3]) -> [f32; 3]
{
    let away = |to: [f32; 3]| return [to[0] - first[0], to[1] - first[1], to[2] - first[2]];
    let ([a, b, c], [p, q, r]) = (away(second), away(third));
    let [x, y, z] = [b * r - c * q, c * p - a * r, a * q - b * p];
    return if z < 0.0 { [-x, -y, -z] } else { [x, y, z] };
}

fn added([a, b, c]: [f32; 3], [x, y, z]: [f32; 3]) -> [f32; 3]
{
    return [a + x, b + y, c + z];
}

/// How far one direction goes along the other.
pub(crate) fn along([a, b, c]: [f32; 3], [x, y, z]: [f32; 3]) -> f32
{
    return a * x + b * y + c * z;
}

/// The same direction, one long. `None` for one that leads nowhere.
pub(crate) fn straight(direction: [f32; 3]) -> Option<[f32; 3]>
{
    let length = along(direction, direction).sqrt();
    return (length > 0.0).then(|| return direction.map(|number| return number / length));
}
