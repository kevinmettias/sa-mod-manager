//! A shape with its textures on it, ready to be painted.

use std::collections::HashMap;
use std::sync::Arc;

use sa_mod_manager_world_scene::{Shape, Surface};

use crate::light::painted;
use crate::skin::Skin;

/// What one surface of a shape looks like.
#[derive(Clone, Debug)]
pub struct Look
{
    pub skin: Option<Arc<Skin>>,
    pub color: [u8; 4],
}

impl Look
{
    /// A surface with this texture on it.
    #[must_use]
    pub fn new(surface: &Surface, skin: Option<&Arc<Skin>>) -> Self
    {
        let skin = skin.map(|skin| return if surface.is_solid { skin.without_holes() } else { Arc::clone(skin) });
        return Self { skin, color: surface.color };
    }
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

/// A triangle, by the numbers of its corners and of its look.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Side
{
    corners: [u32; 3],
    look: u32,
    /// Something behind it can be seen through it.
    pub(crate) is_open: bool,
}

#[derive(Debug, Default)]
pub struct Solid
{
    corners: Vec<Corner>,
    pub(crate) sides: Vec<Side>,
    groups: Vec<Bounds>,
    pub(crate) looks: Vec<Look>,
}

/// Keep the original drawing order, but skip whole runs of faces on large
/// buildings and terrain when only a small part reaches the current tile.
const GROUP: usize = 32;

#[derive(Debug)]
struct Bounds
{
    middle: [f32; 3],
    reach: f32,
}

impl Bounds
{
    fn around(sides: &[Side], corners: &[Corner]) -> Self
    {
        let mut low = [f32::MAX; 3];
        let mut high = [f32::MIN; 3];
        for point in sides.iter().flat_map(|side| return side.corners).filter_map(|index| return at(corners, index))
        {
            for ((low, high), at) in low.iter_mut().zip(&mut high).zip(point.place)
            {
                *low = low.min(at);
                *high = high.max(at);
            }
        }
        let middle = added(low, high).map(|value| return value * 0.5);
        let diagonal = added(high, low.map(|value| return -value));
        // Leave room for rounding when the centre and corners are turned separately.
        let reach = along(diagonal, diagonal).sqrt() * 0.5 + 0.02;
        return Self { middle, reach };
    }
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
        let mut corners = Corners { shape, together, kept: Vec::new(), smooth: vec![None; shape.places.len()] };
        let mut sides = Vec::with_capacity(shape.faces.len());
        for (face, flat) in shape.faces.iter().zip(flat)
        {
            let side = flat.and_then(|(places, own)| {
                let own = straight(own)?;
                let look = looks.get(usize::try_from(face.surface).ok()?)?;
                let ([a, b, c], [p, q, r]) = (face.corners, places);
                let numbers = [corners.number_of(a, p, own)?, corners.number_of(b, q, own)?, corners.number_of(c, r, own)?];
                let is_open = look.color[3] < u8::MAX
                    || look.skin.as_ref().is_some_and(|skin| return skin.is_open())
                    || numbers.iter().any(|number| return at(&corners.kept, *number).is_some_and(|corner| return corner.light[3] < u8::MAX));
                return Some(Side { corners: numbers, look: face.surface, is_open });
            });
            sides.extend(side);
        }
        let groups = sides.chunks(GROUP).map(|chunk| return Bounds::around(chunk, &corners.kept)).collect();
        return Self { corners: corners.kept, sides, groups, looks };
    }

    pub(crate) fn sides_in(&self, touches: impl Fn([f32; 3], f32) -> bool) -> impl Iterator<Item = (usize, &Side)>
    {
        return self.sides.chunks(GROUP).zip(&self.groups).enumerate()
            .filter(move |(_, (_, bounds))| return touches(bounds.middle, bounds.reach))
            .flat_map(|(number, (chunk, _))| return (number.saturating_mul(GROUP)..).zip(chunk));
    }

    /// The corners of one of its triangles.
    pub(crate) fn corners_of(&self, side: &Side) -> Option<[Corner; 3]>
    {
        let [first, second, third] = side.corners.map(|corner| return at(&self.corners, corner));
        return Some([first?, second?, third?]);
    }

    pub(crate) fn look_of(&self, side: &Side) -> Option<&Look>
    {
        return self.looks.get(usize::try_from(side.look).ok()?);
    }

    /// How many bytes it takes without its textures, which it may share with others.
    #[must_use]
    pub fn weight(&self) -> usize
    {
        let corners = self.corners.len().saturating_mul(size_of::<Corner>());
        let groups = self.groups.len().saturating_mul(size_of::<Bounds>());
        return self.sides.len().saturating_mul(size_of::<Side>()).saturating_add(corners).saturating_add(groups);
    }

    /// The textures on it.
    pub fn skins(&self) -> impl Iterator<Item = &Arc<Skin>>
    {
        return self.looks.iter().filter_map(|look| return look.skin.as_ref());
    }
}

/// The corners of a solid while it is made.
struct Corners<'a>
{
    shape: &'a Shape,
    /// Which way the surface looks at a place, from all triangles that meet there.
    together: HashMap<[i32; 3], [f32; 3]>,
    kept: Vec<Corner>,
    /// The corner of each number of the shape where the surface is smooth, once it is kept.
    smooth: Vec<Option<u32>>,
}

impl Corners<'_>
{
    /// The number under which a corner of a triangle that looks `own` way is kept.
    fn number_of(&mut self, number: u32, place: [f32; 3], own: [f32; 3]) -> Option<u32>
    {
        let smooth = self.together.get(&near(place)).copied().and_then(straight).filter(|smooth| return along(*smooth, own) > SMOOTH);
        let slot = smooth.and(self.smooth.get_mut(usize::try_from(number).ok()?));
        if let Some(Some(kept)) = slot.as_deref()
        {
            return Some(*kept);
        }
        let own_number = u32::try_from(self.kept.len()).ok()?;
        self.kept.push(Corner {
            place,
            on_texture: at(&self.shape.on_texture, number)?,
            light: painted(at(&self.shape.light, number)?),
            upright: smooth.unwrap_or(own),
        });
        if let Some(slot) = slot
        {
            *slot = Some(own_number);
        }
        return Some(own_number);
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
