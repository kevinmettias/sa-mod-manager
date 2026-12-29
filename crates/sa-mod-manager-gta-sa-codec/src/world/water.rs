//! The water (`data/water.dat`): faces with three or four corners, each corner with its
//! place and how the water moves there.

use sa_mod_manager_world_scene::WaterFace;

const CORNER_PARTS: usize = 7;
/// The last number of a line is odd for water that is seen.
const IS_SEEN: u32 = 1;

pub(super) fn faces(bytes: &[u8]) -> Vec<WaterFace>
{
    return String::from_utf8_lossy(bytes).lines().filter_map(line_faces).flatten().collect();
}

fn line_faces(line: &str) -> Option<Vec<WaterFace>>
{
    let numbers: Vec<f32> = line.split_whitespace().map(|part| return part.parse().ok()).collect::<Option<_>>()?;
    let corners: Vec<[f32; 3]> = numbers.chunks_exact(CORNER_PARTS).filter_map(|corner| return corner.first_chunk().copied()).collect();
    let is_seen = match numbers.chunks_exact(CORNER_PARTS).remainder()
    {
        // cast: allow the number is one of four small ones
        [last] => *last as u32 & IS_SEEN == IS_SEEN,
        _ => true,
    };
    if !is_seen
    {
        return None;
    }
    return match *corners
    {
        [first, second, third] => Some(vec![WaterFace { corners: [first, second, third] }]),
        // They come row by row, so the second and the third lie across from each other.
        [first, second, third, fourth] => Some(vec![WaterFace { corners: [first, second, third] }, WaterFace { corners: [third, second, fourth] }]),
        _ => None,
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_face_with_four_corners_becomes_two()
    {
        let corner = |x: f32, y: f32| return format!("{x} {y} 0.5 0 0 0.1 0.2 ");
        let four = [corner(0.0, 0.0), corner(9.0, 0.0), corner(0.0, 9.0), corner(9.0, 9.0)].concat();
        let three = [corner(0.0, 0.0), corner(9.0, 0.0), corner(0.0, 9.0)].concat();
        let text = format!("processed\r\n{four} 1\r\n{three} 1\r\n{three} 0\r\n");
        let faces = faces(text.as_bytes());
        assert_eq!(faces.len(), 3, "two of the first, one of the second, and the third is not seen");
        assert_eq!(faces.get(1).map(|face| return face.corners), Some([[0.0, 9.0, 0.5], [9.0, 0.0, 0.5], [9.0, 9.0, 0.5]]));
    }
}
