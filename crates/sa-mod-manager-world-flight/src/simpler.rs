//! Shapes with fewer triangles, for things that are small in the picture.
//!
//! A game of today has a bin of two thousand triangles, and from above a city there are ten
//! thousand of them, three points large each. Corners that would lie on the same point of the
//! picture become one here, and what is no triangle then is left out. The corners themselves
//! stay as they are, so a simpler version is nothing but another list of their numbers.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::camera::{across, along, minus};
use crate::mesh::{CORNER_BYTES, Cover, Mesh, Part};

/// The simpler versions are drawn of what reaches less far on the picture than so many points.
const UP_TO: [f32; 3] = [96.0, 24.0, 6.0];
/// How many versions there are together with the shape itself.
pub(crate) const LEVELS: usize = 1 + UP_TO.len();
/// No corner moves by more points than about this.
const MOVED: f32 = 1.5;
/// A triangle whose corners fall together is still seen when it is so many times longer than
/// they moved: a side of a lamp post.
const LONG: f32 = 1.6;
/// So many of these are enough between the same two places.
const SIDES_OF_A_POST: u8 = 3;
/// Shapes with fewer triangles stay as they are.
const FEW: u32 = 40;
/// A version has to have fewer than this share of the triangles of the finer one.
const WORTH_IT: f32 = 0.8;
/// It has to cover as much as the shape itself does, between these two shares. The crown of a
/// tree is made of loose leaves: nothing would be left of it, or a few leaves as large as a
/// house. What is solid has much on its inside and in its corners that nobody misses.
const COVERED: std::ops::Range<f32> = 0.75..1.25;
const COVERED_WHEN_SOLID: std::ops::Range<f32> = 0.3..2.0;
/// Of so many leaves at least one stays, or a few would lie across the whole crown.
const LEAVES: usize = 6;

/// Which version is drawn of something that reaches so many points far on the picture.
pub(crate) fn level_of(size: f32) -> usize
{
    return UP_TO.iter().filter(|most| return size < **most).count();
}

/// Mixes a key of 64 bits. The usual way to do it is made against strangers who choose the
/// keys, and takes several times as long.
#[derive(Default)]
struct Mixed(u64);

impl Hasher for Mixed
{
    fn finish(&self) -> u64
    {
        return self.0;
    }

    fn write(&mut self, bytes: &[u8])
    {
        for byte in bytes
        {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, number: u64)
    {
        let mixed = (self.0 ^ number).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = mixed ^ (mixed >> 32);
    }
}

type ByKey<T> = HashMap<u64, T, BuildHasherDefault<Mixed>>;

/// Where a corner lies, and the layer of its texture.
fn corner_at(corners: &[u8], number: u32) -> Option<([f32; 3], u32)>
{
    let start = usize::try_from(number).ok()?.checked_mul(CORNER_BYTES)?;
    let (numbers, _) = corners.get(start..start.checked_add(CORNER_BYTES)?)?.as_chunks::<4>();
    let [x, y, z, .., layer] = numbers else
    {
        return None;
    };
    return Some(([x, y, z].map(|bytes| return f32::from_le_bytes(*bytes)), u32::from_le_bytes(*layer)));
}

/// The lowest corner of the box around a shape, its middle, and half of its diagonal.
fn extent(corners: &[u8]) -> ([f32; 3], [f32; 3], f32)
{
    let (mut least, mut most) = ([f32::MAX; 3], [f32::MIN; 3]);
    let count = u32::try_from(corners.len() / CORNER_BYTES).unwrap_or(u32::MAX);
    for (place, _) in (0..count).filter_map(|number| return corner_at(corners, number))
    {
        for ((least, most), own) in least.iter_mut().zip(&mut most).zip(place)
        {
            (*least, *most) = (least.min(own), most.max(own));
        }
    }
    let sum: f32 = least.iter().zip(most).map(|(least, most)| return (most - least).max(0.0).powi(2)).sum();
    let mut both = least.iter().zip(most);
    let middle = std::array::from_fn(|_| return both.next().map_or(0.0, |(least, most)| return f32::midpoint(*least, most)));
    return (least, middle, sum.sqrt() / 2.0);
}

/// One part with corners that lie less than a cell apart as one.
struct Thinned<'a>
{
    corners: &'a [u8],
    least: [f32; 3],
    cell: f32,
    middle: [f32; 3],
    /// The corner that stands for all in a cell with the same texture: the one farthest out, so
    /// that the thing stays as large as it is. With it, how far out that is.
    chosen: ByKey<(u32, f32)>,
    /// The triangles that are there, by their cells.
    there: ByKey<u8>,
}

impl Thinned<'_>
{
    /// The number of the cell a corner lies in, for each texture another one.
    fn cell_of(&self, (place, layer): ([f32; 3], u32)) -> u64
    {
        // cast: allow a shape has some hundred cells to each side
        let [x, y, z] = [0, 1, 2].map(|axis: usize| {
            let of = |place: &[f32; 3]| return place.get(axis).copied().unwrap_or_default();
            return ((of(&place) - of(&self.least)) / self.cell) as u64 & 0xFFFF;
        });
        return x | (y << 16) | (z << 32) | (u64::from(layer & 0xFFFF) << 48);
    }

    /// Learn of a corner that is in the part.
    fn look_at(&mut self, number: u32)
    {
        let Some((place, layer)) = corner_at(self.corners, number) else
        {
            return;
        };
        let out: f32 = place.iter().zip(self.middle).map(|(own, middle)| return (own - middle).powi(2)).sum();
        let cell = self.cell_of((place, layer));
        let chosen = self.chosen.entry(cell).or_insert((number, out));
        if out > chosen.1
        {
            *chosen = (number, out);
        }
    }

    fn triangle(&mut self, [one, two, three]: [u32; 3]) -> Option<[u32; 3]>
    {
        let corners = [corner_at(self.corners, one)?, corner_at(self.corners, two)?, corner_at(self.corners, three)?];
        let cells = corners.map(|corner| return self.cell_of(corner));
        let mut sorted = cells;
        sorted.sort_unstable();
        let [first, middle, last] = sorted;
        let key = first.rotate_left(7).wrapping_mul(31) ^ middle.rotate_left(29).wrapping_mul(17) ^ last;
        let is_flat = first == middle || middle == last;
        if is_flat && !self.is_long(corners.map(|(place, _)| return place))
        {
            return None;
        }
        let count = self.there.entry(key).or_default();
        *count = count.saturating_add(1);
        if *count > if is_flat { SIDES_OF_A_POST } else { 1 }
        {
            return None;
        }
        if is_flat
        {
            return Some([one, two, three]);
        }
        let [a, b, c] = cells;
        return Some([(a, one), (b, two), (c, three)].map(|(cell, number)| return self.chosen.get(&cell).map_or(number, |(chosen, _)| return *chosen)));
    }

    fn is_long(&self, [one, two, three]: [[f32; 3]; 3]) -> bool
    {
        let side = |from: [f32; 3], to: [f32; 3]| return from.iter().zip(to).map(|(from, to)| return (from - to).powi(2)).sum::<f32>();
        let longest = side(one, two).max(side(two, three)).max(side(three, one));
        return longest > (self.cell * LONG).powi(2);
    }
}

/// How large the triangles of these corners are together.
fn area(corners: &[u8], numbers: &[u32]) -> f32
{
    let of = |triangle: &[u32; 3]| {
        let [one, two, three] = triangle.map(|number| return corner_at(corners, number).map_or([0.0; 3], |(place, _)| return place));
        let slope = across(minus(two, one), minus(three, one));
        return along(slope, slope).sqrt() / 2.0;
    };
    return numbers.as_chunks::<3>().0.iter().map(of).sum();
}

/// Add the simpler versions of a shape to its numbers. Returns the parts of all versions, those
/// of the shape itself first.
pub(crate) fn versions(mesh: &mut Mesh) -> [Vec<Part>; LEVELS]
{
    let count = |parts: &[Part]| return parts.iter().map(|part| return part.count).sum::<u32>();
    let mut finest = std::iter::repeat_n(std::mem::take(&mut mesh.parts), LEVELS);
    let mut versions: [Vec<Part>; LEVELS] = std::array::from_fn(|_| return finest.next().unwrap_or_default());
    let [itself, simpler @ ..] = &mut versions;
    let (least, middle, reach) = extent(&mesh.corners);
    if count(itself) < FEW.saturating_mul(3) || reach <= 0.0
    {
        return versions;
    }
    let all = |number: u32| return usize::try_from(number).unwrap_or(usize::MAX);
    let numbers_of = |part: &Part| return all(part.first)..all(part.first.saturating_add(part.count));
    let areas: Vec<f32> = itself.iter().map(|part| return area(&mesh.corners, mesh.numbers.get(numbers_of(part)).unwrap_or_default())).collect();
    let mut finer = itself.clone();
    for (version, most) in simpler.iter_mut().zip(UP_TO)
    {
        let cell = reach * MOVED / most;
        let mut parts = Vec::with_capacity(finer.len());
        let before = mesh.numbers.len();
        for (part, whole) in finer.iter().zip(&areas)
        {
            let first = mesh.numbers.len();
            let mut thinned = Thinned { corners: &mesh.corners, least, cell, middle, chosen: ByKey::default(), there: ByKey::default() };
            let end = part.first.saturating_add(part.count);
            for number in mesh.numbers.get(numbers_of(part)).unwrap_or_default()
            {
                thinned.look_at(*number);
            }
            for number in (part.first..end).step_by(3)
            {
                let at = |more: u32| return mesh.numbers.get(usize::try_from(number.saturating_add(more)).ok()?).copied();
                let there = at(0).zip(at(1)).zip(at(2)).map(|((one, two), three)| return [one, two, three]);
                if let Some(triangle) = there.and_then(|triangle| return thinned.triangle(triangle))
                {
                    mesh.numbers.extend(triangle);
                }
            }
            let covered = area(&mesh.corners, mesh.numbers.get(first..).unwrap_or_default()) / whole.max(f32::MIN_POSITIVE);
            let is_good = match part.cover
            {
                Cover::Solid | Cover::Layer(_) => COVERED_WHEN_SOLID.contains(&covered),
                Cover::Holed | Cover::Thin => COVERED.contains(&covered) && mesh.numbers.len().saturating_sub(first).saturating_mul(LEAVES) >= all(part.count),
            };
            if !is_good
            {
                mesh.numbers.truncate(first);
                parts.push(*part);
                continue;
            }
            let [first, end] = [first, mesh.numbers.len()].map(|number| return u32::try_from(number).unwrap_or(u32::MAX));
            parts.push(Part { first, count: end.saturating_sub(first), ..*part });
        }
        // cast: allow this is a share
        if (count(&parts) as f32) < count(&finer) as f32 * WORTH_IT
        {
            finer = parts;
        }
        else
        {
            mesh.numbers.truncate(before);
        }
        version.clone_from(&finer);
    }
    return versions;
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests
{
    use super::*;

    fn mesh_of(places: &[[f32; 3]], numbers: Vec<u32>) -> Mesh
    {
        let corner = |[x, y, z]: &[f32; 3]| {
            let mut bytes: Vec<u8> = [*x, *y, *z].into_iter().flat_map(f32::to_le_bytes).collect();
            bytes.resize(CORNER_BYTES, 0);
            return bytes;
        };
        let count = u32::try_from(numbers.len()).expect("a small shape");
        return Mesh { corners: places.iter().flat_map(corner).collect(), numbers, parts: vec![Part { cover: Cover::Solid, page: 3, first: 0, count }] };
    }

    /// A sheet of so many squares to each side, one metre wide, that is bent like a hill.
    fn hill(squares: u32) -> Mesh
    {
        let side = squares + 1;
        let share = |number: u32| return number as f32 / squares as f32;
        let places: Vec<[f32; 3]> = (0..side * side).map(|number| return [share(number % side), share(number / side), (share(number % side) * 3.0).sin() * 0.3]).collect();
        let square = |number: u32| return [number, number + 1, number + side, number + 1, number + side + 1, number + side];
        let numbers = (0..side * squares).filter(|number| return number % side < squares).flat_map(square).collect();
        return mesh_of(&places, numbers);
    }

    fn triangles(parts: &[Part]) -> u32
    {
        return parts.iter().map(|part| return part.count / 3).sum();
    }

    #[test]
    fn the_smaller_a_thing_the_fewer_triangles_it_has()
    {
        let mut mesh = hill(120);
        let versions = versions(&mut mesh).map(|parts| return triangles(&parts));
        let [itself, near, far, farthest] = versions;
        assert_eq!(itself, 28_800);
        assert!(near < 20_000 && far < 1_500 && farthest < 120 && farthest > 8, "{versions:?}");
        assert_eq!([400.0, 96.0, 95.0, 23.0, 5.0].map(level_of), [0, 0, 1, 2, 3]);
    }

    #[test]
    fn a_simpler_version_covers_the_same_ground()
    {
        let mut mesh = hill(120);
        let [.., farthest] = versions(&mut mesh);
        let area: f32 = farthest.iter().flat_map(|part| return part.first..part.first + part.count).collect::<Vec<u32>>().chunks(3).map(|numbers| {
            let [one, two, three] = [0, 1, 2].map(|at: usize| {
                let number = mesh.numbers.get(usize::try_from(*numbers.get(at).expect("a triangle")).expect("a number")).expect("a corner");
                return corner_at(&mesh.corners, *number).expect("a corner").0;
            });
            return ((two[0] - one[0]) * (three[1] - one[1]) - (two[1] - one[1]) * (three[0] - one[0])).abs() / 2.0;
        }).sum();
        assert!(area > 0.85 && area < 1.1, "{area} of a square metre");
    }

    #[test]
    fn a_post_is_still_there_from_afar()
    {
        // Eight sides, five metres high and ten centimetres wide, in rings of half a metre.
        let ring = |level: u32| return (0..8).map(move |side: u32| {
            let (sine, cosine) = (side as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            return [cosine * 0.05, sine * 0.05, level as f32 * 0.5];
        });
        let places: Vec<[f32; 3]> = (0..11).flat_map(ring).collect();
        let numbers = (0..10_u32).flat_map(|level| return (0..8_u32).flat_map(move |side| {
            let (here, next) = (level * 8 + side, level * 8 + (side + 1) % 8);
            return [here, next, here + 8, next, next + 8, here + 8];
        })).collect();
        let mut mesh = mesh_of(&places, numbers);
        let [itself, _, far, _] = versions(&mut mesh);
        assert_eq!(triangles(&itself), 160);
        assert!(triangles(&far) > 10 && triangles(&far) < 100, "it does not vanish: {}", triangles(&far));
    }

    #[test]
    fn a_tree_keeps_its_leaves()
    {
        // Two hundred loose leaves of thirty centimetres, all over a ball of six metres.
        let places: Vec<[f32; 3]> = (0..200_u32).flat_map(|leaf| {
            let (turn, up) = (leaf as f32 * 2.4, leaf as f32 / 100.0 - 1.0);
            let out = (1.0 - up * up).max(0.0).sqrt();
            let [x, y, z] = [turn.cos() * out * 3.0, turn.sin() * out * 3.0, up * 3.0];
            return [[x, y, z], [x + 0.3, y, z], [x, y, z + 0.3]];
        }).collect();
        let mut mesh = mesh_of(&places, (0..600).collect());
        mesh.parts.iter_mut().for_each(|part| part.cover = Cover::Holed);
        let counts = versions(&mut mesh).map(|parts| return triangles(&parts));
        assert!(counts.iter().all(|count| return *count > 140), "{counts:?}");
    }

    #[test]
    fn a_box_stays_as_it_is()
    {
        let mut mesh = mesh_of(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], vec![0, 1, 2]);
        assert!(versions(&mut mesh).iter().all(|parts| return triangles(parts) == 1));
        assert_eq!(mesh.numbers.len(), 3);
    }
}
