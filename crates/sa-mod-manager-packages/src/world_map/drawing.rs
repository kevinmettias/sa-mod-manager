//! The map as shapes, for a game that has it so. It lies over the picture, which
//! stays for what the shapes leave open and for a game whose shapes cannot be read.

use std::path::Path;

pub use sa_mod_manager_map_drawing::{Corner, MapDrawing, Painting, PictureArea};

use super::schema::TransformSpec;
use super::transform::MapTransform;
use crate::adapter_codecs::CodecSet;
use crate::prelude::AppError;

/// Where the shapes come from.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawingSource
{
    pub codec: String,
    /// How the game's coordinates lie on the package's own picture. What the user
    /// adjusts moves the marks and not the picture, so it leaves the shapes alone too.
    pub transform: TransformSpec,
}

/// Read the shapes, in the coordinates of the game.
pub(super) fn load_drawing(source: &DrawingSource, codecs: &CodecSet, install_root: &Path) -> Result<MapDrawing, AppError>
{
    let drawing = codecs.map_drawing(&source.codec, install_root)?;
    return drawing.ok_or_else(|| return AppError::Usage(format!("codec `{}` gives none for this install", source.codec)));
}

/// Put the shapes on a picture of this size.
pub(super) fn placed_on(drawing: MapDrawing, source: &DrawingSource, [width, height]: [u32; 2]) -> Result<MapDrawing, AppError>
{
    let transform = MapTransform::fit(&source.transform, f64::from(width), f64::from(height))?;
    return Ok(drawing.moved(|[x, y]| {
        // cast: allow a place on a picture is far below what an f32 holds to a thousandth
        return transform.world_to_pixel([f64::from(x), f64::from(y)]).map(|at| return at as f32);
    }));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::schema::parse_world_map;

    const SHAPES: &str = r#"
no_markers = "nothing is marked here"

[image]
source = { codec = "demo.map" }
drawing = { codec = "demo.shapes" }

[transform]
world_min = [-1000.0, -1000.0]
world_max = [1000.0, 1000.0]
image_y_down = true
calibration = []
"#;

    #[test]
    fn the_shapes_lie_where_their_coordinates_are_on_the_picture()
    {
        let source = parse_world_map(SHAPES).expect("the map parses").drawing.expect("it has shapes");
        assert_eq!(source.codec, "demo.shapes");
        let corner = |x: f32, y: f32| return Corner { place: [x, y], color: [1, 2, 3] };
        let drawing = MapDrawing { corners: vec![corner(0.0, 0.0), corner(-1000.0, 1000.0), corner(500.0, -1000.0)], triangles: vec![[0, 1, 2]] };
        let placed = placed_on(drawing, &source, [400, 200]).expect("the shapes on the picture");
        let expected = [[200.0, 100.0], [0.0, 0.0], [300.0, 200.0]];
        for (corner, [x, y]) in placed.corners.iter().zip(expected)
        {
            assert!((corner.place[0] - x).abs() < 0.01 && (corner.place[1] - y).abs() < 0.01, "{:?} at {x}, {y}", corner.place);
        }
        assert_eq!(placed.triangles, vec![[0, 1, 2]]);
    }

    #[test]
    fn shapes_need_the_bounds_of_the_world_and_the_name_of_a_codec()
    {
        let (head, _) = SHAPES.split_once("world_min").expect("the bounds");
        let refused = parse_world_map(&format!("{head}image_y_down = true\ncalibration = []\n")).expect_err("nothing says where they lie");
        assert!(refused.to_string().contains("`drawing`"), "{refused}");
        let refused = parse_world_map(&SHAPES.replace("demo.shapes", "")).expect_err("no codec");
        assert!(refused.to_string().contains("codec is empty"), "{refused}");
        let without = SHAPES.replace("drawing = { codec = \"demo.shapes\" }", "");
        assert_eq!(parse_world_map(&without).expect("the map parses").drawing, None);
    }
}
