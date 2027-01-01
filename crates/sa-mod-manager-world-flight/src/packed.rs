//! Shapes that are ready for the graphics card: the bytes of several bodies in one piece. The
//! threads that read them put them together, so that the window only hands them over. A block
//! of a city has up to fourteen megabytes, and a picture has a few milliseconds.

use crate::mesh::{CORNER_BYTES, Cover, Mesh, Part};
use crate::simpler::{LEVELS, versions};

/// One of the bodies in it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PackedBody
{
    pub(crate) number: u32,
    /// The number of its first corner.
    pub(crate) corner: usize,
    /// It itself, and then its simpler versions.
    pub(crate) versions: [Version<Part>; LEVELS],
}

/// What is drawn of a body in one of its versions.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Version<P>
{
    pub(crate) parts: Vec<P>,
    /// The same for a shadow, for which all that nothing is seen through is one part.
    pub(crate) in_shadow: Vec<P>,
}

#[derive(Debug, Default)]
pub(crate) struct Packed
{
    /// All corners, and then the numbers of the corners of all triangles. It is as long as
    /// some whole corners, so that something else can lie right behind it.
    pub(crate) bytes: Vec<u8>,
    /// So many of the bytes are corners.
    pub(crate) of_corners: usize,
    /// Those that have a triangle.
    pub(crate) bodies: Vec<PackedBody>,
    /// Those that were read too and have none.
    pub(crate) empty: Vec<u32>,
}

impl Packed
{
    pub(crate) fn of(meshes: Vec<(u32, Mesh)>) -> Self
    {
        let empty = meshes.iter().filter(|(_, mesh)| return mesh.numbers.is_empty()).map(|(number, _)| return *number).collect();
        // The simpler versions are more numbers behind those of a mesh.
        let there: Vec<(u32, Mesh, [Vec<Part>; LEVELS])> = meshes
            .into_iter()
            .filter(|(_, mesh)| return !mesh.numbers.is_empty())
            .map(|(number, mut mesh)| {
                let versions = versions(&mut mesh);
                return (number, mesh, versions);
            })
            .collect();
        let of_corners: usize = there.iter().map(|(_, mesh, _)| return mesh.corners.len()).sum();
        let numbers: usize = there.iter().map(|(_, mesh, _)| return mesh.numbers.len()).sum();
        let mut bytes: Vec<u8> = Vec::with_capacity(of_corners.saturating_add(numbers.saturating_mul(4)).next_multiple_of(CORNER_BYTES));
        let mut bodies = Vec::with_capacity(there.len());
        let mut before = 0_u32;
        for (number, mesh, versions) in &there
        {
            let versions = versions.each_ref().map(|parts| {
                let parts: Vec<Part> = parts.iter().map(|part| return Part { first: part.first.saturating_add(before), ..*part }).collect();
                return Version { in_shadow: shadow_parts(&parts), parts };
            });
            bodies.push(PackedBody { number: *number, corner: bytes.len() / CORNER_BYTES, versions });
            bytes.extend_from_slice(&mesh.corners);
            before = before.saturating_add(u32::try_from(mesh.numbers.len()).unwrap_or(u32::MAX));
        }
        for (_, mesh, _) in &there
        {
            bytes.extend(mesh.numbers.iter().flat_map(|number| return number.to_le_bytes()));
        }
        bytes.resize(bytes.len().next_multiple_of(CORNER_BYTES), 0);
        return Self { bytes, of_corners, bodies, empty };
    }
}

/// The parts of a shadow: those one after the other that are solid, whatever is on them, in
/// one. Of what is thin like glass there is none.
fn shadow_parts(parts: &[Part]) -> Vec<Part>
{
    let mut together: Vec<Part> = Vec::new();
    for part in parts.iter().filter(|part| return matches!(part.cover, Cover::Solid | Cover::Holed))
    {
        match together.last_mut()
        {
            Some(last) if last.cover == Cover::Solid && part.cover == Cover::Solid && last.first.saturating_add(last.count) == part.first => last.count = last.count.saturating_add(part.count),
            _ => together.push(*part),
        }
    }
    return together;
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn part(cover: Cover, page: u32, first: u32, count: u32) -> Part
    {
        return Part { cover, page, first, count };
    }

    #[test]
    fn for_a_shadow_all_that_is_solid_is_one_part()
    {
        let parts = [part(Cover::Solid, 1, 0, 30), part(Cover::Solid, 4, 30, 12), part(Cover::Holed, 2, 42, 6), part(Cover::Holed, 3, 48, 6), part(Cover::Thin, 1, 54, 3)];
        assert_eq!(shadow_parts(&parts), [part(Cover::Solid, 1, 0, 42), part(Cover::Holed, 2, 42, 6), part(Cover::Holed, 3, 48, 6)]);
    }

    #[test]
    fn several_bodies_lie_in_one_piece()
    {
        let mesh = |corners: usize, numbers: &[u32]| {
            let count = u32::try_from(numbers.len()).expect("a few");
            return Mesh { corners: vec![7; corners * CORNER_BYTES], numbers: numbers.to_vec(), parts: vec![part(Cover::Holed, 0, 0, count)] };
        };
        let packed = Packed::of(vec![(4, mesh(3, &[0, 1, 2])), (5, Mesh::default()), (9, mesh(4, &[0, 1, 2, 1, 2, 3]))]);
        assert_eq!((packed.of_corners, packed.empty.as_slice()), (7 * CORNER_BYTES, [5].as_slice()));
        assert_eq!(packed.bytes.len(), 9 * CORNER_BYTES, "the nine numbers fill up two corners");
        let found: Vec<(u32, usize, u32)> = packed.bodies.iter().flat_map(|body| return body.versions[0].parts.iter().map(|part| return (body.number, body.corner, part.first))).collect();
        assert_eq!(found, [(4, 0, 0), (9, 3, 3)], "what has no triangle is not in it");
        let last = packed.bytes.get(packed.of_corners + 8 * 4..packed.of_corners + 9 * 4).expect("the ninth number");
        assert_eq!(last, 3_u32.to_le_bytes());
    }
}
