//! The water (`water.dat`): faces with four corners, each corner with its place and how the
//! water moves there.

use sa_mod_manager_world_scene::WaterFace;

const CORNER_PARTS: usize = 7;
const CORNERS: usize = 4;
/// Where the kind of a face stands; it is odd for water that is seen.
const KIND: usize = CORNER_PARTS * CORNERS;

pub(super) fn faces(text: &str) -> Vec<WaterFace>
{
    return text.lines().filter_map(line_faces).flatten().collect();
}

fn line_faces(line: &str) -> Option<[WaterFace; 2]>
{
    let numbers: Vec<f32> = line.split_whitespace().map(|part| return part.parse().ok().filter(|number: &f32| return number.is_finite())).collect::<Option<_>>()?;
    // cast: allow the number is a small one
    let is_seen = (*numbers.get(KIND)? as u32) % 2 == 1;
    let corners: Vec<[f32; 3]> = numbers.get(..KIND)?.chunks_exact(CORNER_PARTS).filter_map(|corner| return corner.first_chunk().copied()).collect();
    // They come row by row, so the second and the third lie across from each other.
    let [first, second, third, fourth] = *corners else
    {
        return None;
    };
    return is_seen.then_some([WaterFace { corners: [first, second, third] }, WaterFace { corners: [third, second, fourth] }]);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_face_that_is_seen_becomes_two_triangles()
    {
        let corner = |x: f32, y: f32| return format!("{x} {y} 0.5 0 0 0.1 0.2 ");
        let four = [corner(0.0, 0.0), corner(9.0, 0.0), corner(0.0, 9.0), corner(9.0, 9.0)].concat();
        let faces = faces(&format!("{four} 5 1.0\r\n{four} 8 0.0\r\n; a note\r\n"));
        assert_eq!(faces.len(), 2, "the second one is not seen");
        assert_eq!(faces.last().map(|face| return face.corners), Some([[0.0, 9.0, 0.5], [9.0, 0.0, 0.5], [9.0, 9.0, 0.5]]));
    }
}
