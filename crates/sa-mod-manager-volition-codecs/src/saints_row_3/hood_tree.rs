//! The ground of a hood, cut out of the tree of planes the game asks whether a
//! place is in it ("The tree of a hood" in `docs/formats/saints-row-3-city.md`).

use crate::prelude::*;
use super::zone_objects::read_f32;

const PLANES_AT: usize = 0x20;
/// The same in the original game, whose head has shorter numbers.
const ORIGINAL_PLANES_AT: usize = 0x10;
const PLANE_BYTES: usize = 16;
const NODE_BYTES: usize = 6;
/// The tree is one of solids. A flat map takes its cut at this height, which is
/// over every street and under no roof of a hood.
const HEIGHT: f64 = 20.0;
/// Farther out than anything of the city.
const FAR: f64 = 10_000.0;
/// A plane that leans less than this from the level is one that is level.
const LEVEL: f64 = 1e-3;
/// More steps than any tree of the game has nodes, for one that goes in a circle.
const MOST_STEPS: usize = 0x1_0000;

type Corners = Vec<[f64; 2]>;

/// A line across the map: what is on its inner side has `x * a + z * b + c >= 0`.
#[derive(Clone, Copy)]
struct Line
{
    a: f64,
    b: f64,
    c: f64,
}

impl Line
{
    fn off(&self, [x, z]: [f64; 2]) -> f64
    {
        return self.a.mul_add(x, self.b.mul_add(z, self.c));
    }

    /// The part of a convex piece on one side.
    fn part_of(&self, piece: &[[f64; 2]], is_inner: bool) -> Corners
    {
        let off = |corner| return if is_inner { self.off(corner) } else { -self.off(corner) };
        if self.a.abs() + self.b.abs() < LEVEL
        {
            return if off([0.0, 0.0]) >= 0.0 { piece.to_vec() } else { Vec::new() };
        }
        let mut part = Vec::new();
        for (corner, next) in piece.iter().zip(piece.iter().cycle().skip(1))
        {
            let (here, there) = (off(*corner), off(*next));
            if here >= 0.0
            {
                part.push(*corner);
            }
            if (here >= 0.0) != (there >= 0.0)
            {
                let share = here / (here - there);
                let ([x, z], [next_x, next_z]) = (corner, next);
                part.push([(next_x - x).mul_add(share, *x), (next_z - z).mul_add(share, *z)]);
            }
        }
        return if part.len() > 2 { part } else { Vec::new() };
    }
}

/// The convex pieces a hood's ground is made of; none when the tree is not whole.
pub(super) fn ground_pieces(tree: &[u8]) -> Vec<Corners>
{
    return pieces(tree).unwrap_or_default();
}

fn pieces(tree: &[u8]) -> Option<Vec<Corners>>
{
    let plane_bytes = usize::try_from(read_u32(tree, 0)?).ok()?.checked_mul(PLANE_BYTES)?;
    // Two numbers that the file does not have yet end the head of the Remastered. The first
    // plane of the original is there, and no plane is without a direction.
    let is_empty = tree.get(ORIGINAL_PLANES_AT..PLANES_AT)?.iter().all(|byte| return *byte == 0);
    let planes_at = if is_empty { PLANES_AT } else { ORIGINAL_PLANES_AT };
    let nodes_at = planes_at.checked_add(plane_bytes)?;
    let node_bytes = usize::try_from(read_u32(tree, 4)?).ok()?.checked_mul(NODE_BYTES)?;
    let planes = tree.get(planes_at..nodes_at)?.as_chunks::<PLANE_BYTES>().0;
    let nodes = tree.get(nodes_at..nodes_at.checked_add(node_bytes)?)?.as_chunks::<NODE_BYTES>().0;
    let mut pieces = Vec::new();
    let mut open = vec![(0_usize, vec![[-FAR, -FAR], [FAR, -FAR], [FAR, FAR], [-FAR, FAR]])];
    let mut steps = 0_usize;
    while let Some((node, piece)) = open.pop()
    {
        steps = steps.checked_add(1).filter(|steps| return *steps <= MOST_STEPS)?;
        let node = nodes.get(node)?;
        let plane = planes.get(usize::from(read_u16(node, 0)?))?;
        let line = Line {
            a: read_f32(plane, 0)?,
            b: read_f32(plane, 8)?,
            c: read_f32(plane, 4)?.mul_add(HEIGHT, read_f32(plane, 12)?),
        };
        for (child_at, is_inner) in [(2, false), (4, true)]
        {
            let part = line.part_of(&piece, is_inner);
            if part.is_empty()
            {
                continue;
            }
            // The root is no node's child: 0 stands for the end, which is the
            // hood on the inner side and not the hood on the other.
            match usize::from(read_u16(node, child_at)?)
            {
                0 if is_inner => pieces.push(part),
                0 => (),
                child => open.push((child, part)),
            }
        }
    }
    return Some(pieces);
}

/// Trees as the game has them, for the tests of what reads one.
#[cfg(test)]
pub(super) mod trees
{
    /// The tree of a box from one corner to the other, which ends at a depth.
    pub(crate) fn box_tree([x0, z0]: [f32; 2], [x1, z1]: [f32; 2]) -> Vec<u8>
    {
        let planes = [[1.0, 0.0, 0.0, -x0], [-1.0, 0.0, 0.0, x1], [0.0, 0.0, 1.0, -z0], [0.0, 0.0, -1.0, z1], [0.0, 1.0, 0.0, 50.0]];
        let nodes = [[0_u16, 0, 1], [1, 0, 2], [2, 0, 3], [3, 0, 4], [4, 0, 0]];
        return tree(&planes, &nodes);
    }

    pub(crate) fn tree(planes: &[[f32; 4]], nodes: &[[u16; 3]]) -> Vec<u8>
    {
        let count = |number: usize| return u32::try_from(number).expect("a small tree").to_le_bytes();
        let mut bytes = [count(planes.len()), count(nodes.len())].concat();
        bytes.resize(super::PLANES_AT, 0);
        bytes.extend(planes.iter().flatten().flat_map(|number| return number.to_le_bytes()));
        bytes.extend(nodes.iter().flatten().flat_map(|number| return number.to_le_bytes()));
        bytes.extend([0, 0]);
        return bytes;
    }
}

#[cfg(test)]
mod tests
{
    use super::trees::{box_tree, tree};
    use super::*;

    fn bounds(piece: &[[f64; 2]]) -> [f64; 4]
    {
        let low = |axis: fn(&[f64; 2]) -> f64| return piece.iter().map(axis).fold(f64::INFINITY, f64::min).round();
        let high = |axis: fn(&[f64; 2]) -> f64| return piece.iter().map(axis).fold(f64::NEG_INFINITY, f64::max).round();
        return [low(|corner| return corner[0]), high(|corner| return corner[0]), low(|corner| return corner[1]), high(|corner| return corner[1])];
    }

    #[test]
    fn a_box_is_cut_out_of_its_planes()
    {
        let pieces = ground_pieces(&box_tree([-20.0, 5.0], [30.0, 45.0]));
        let [piece] = pieces.as_slice() else { panic!("one piece: {pieces:?}") };
        assert_eq!(bounds(piece).map(|number| return number.to_string()), ["-20", "30", "5", "45"]);
    }

    #[test]
    fn the_tree_of_the_original_game_has_a_shorter_head()
    {
        let mut original = box_tree([-20.0, 5.0], [30.0, 45.0]);
        let pieces = ground_pieces(&original);
        original.drain(ORIGINAL_PLANES_AT..PLANES_AT);
        assert_eq!(ground_pieces(&original), pieces);
        assert_eq!(pieces.len(), 1);
    }

    #[test]
    fn a_level_plane_decides_by_the_height_of_the_cut()
    {
        // Solid below 10 only, so that the cut above it is empty.
        let planes = [[1.0, 0.0, 0.0, 0.0], [-1.0, 0.0, 0.0, 9.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, -1.0, 9.0], [0.0, -1.0, 0.0, 10.0]];
        let nodes = [[0, 0, 1], [1, 0, 2], [2, 0, 3], [3, 0, 4], [4, 0, 0]];
        assert!(ground_pieces(&tree(&planes, &nodes)).is_empty());
    }

    #[test]
    fn a_hood_of_two_parts_has_both()
    {
        // Left of -5 and right of 5, each within 20 of the middle.
        let planes = [[-1.0, 0.0, 0.0, -5.0], [1.0, 0.0, 0.0, -5.0], [-1.0, 0.0, 0.0, 20.0], [1.0, 0.0, 0.0, 20.0], [0.0, 0.0, -1.0, 9.0], [0.0, 0.0, 1.0, 9.0]];
        let nodes = [[0, 1, 4], [1, 0, 2], [2, 0, 3], [4, 0, 6], [3, 0, 5], [4, 0, 6], [5, 0, 0]];
        let mut found: Vec<[i64; 2]> = ground_pieces(&tree(&planes, &nodes))
            .iter()
            .map(|piece| return bounds(piece))
            .map(|[low, high, ..]| return [low, high].map(|number| return number.to_string().parse().expect("a whole number")))
            .collect();
        found.sort_unstable();
        assert_eq!(found, [[-20, -5], [5, 20]]);
    }

    #[test]
    fn a_tree_that_is_cut_off_or_goes_in_a_circle_has_no_ground()
    {
        let whole = box_tree([0.0, 0.0], [9.0, 9.0]);
        for length in 0..whole.len().saturating_sub(2)
        {
            assert!(ground_pieces(whole.get(..length).expect("a part of it")).is_empty(), "{length} bytes");
        }
        assert!(ground_pieces(&tree(&[[1.0, 0.0, 0.0, 0.0]], &[[0, 1, 1], [0, 1, 1]])).is_empty());
    }
}
