//! The map as shapes, for a game that has it so or whose world can be drawn. It lies
//! over the picture, which stays for what the shapes leave open and for a game whose
//! shapes cannot be read.

mod kept;

use std::path::Path;

pub use sa_mod_manager_map_drawing::{Corner, MapDrawing, Painting, PictureArea, PlacedDrawing};

use super::schema::TransformSpec;
use super::transform::MapTransform;
use crate::adapter_codecs::{CodecSet, own_words};
use crate::prelude::AppError;

/// Where the shapes come from.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawingSource
{
    pub codec: String,
    /// How the game's coordinates lie on the package's own picture. What the user
    /// adjusts moves the marks and not the picture, so it leaves the shapes alone too.
    pub transform: TransformSpec,
    /// Making them takes a while, so they are kept in the manager's folder of the game
    /// until its files change.
    pub is_kept: bool,
}

/// Read the shapes of the map of the package `package_id`, in the coordinates of the
/// game: those that were kept, or else out of the game's files in `install_root`.
///
/// # Errors
///
/// When the package has no such codec, or it cannot read the files.
pub fn read_drawing(package_id: &str, source: &DrawingSource, game_root: &Path, install_root: &Path) -> Result<MapDrawing, AppError>
{
    return drawing_from(source, &super::model::codecs_of_package(package_id)?, game_root, install_root);
}

/// What the notes of a map say when its shapes could not be read.
#[must_use]
pub fn unread_note(reason: &AppError) -> String
{
    return format!("The map is not as sharp from close by as it could be: {}", own_words(reason));
}

fn drawing_from(source: &DrawingSource, codecs: &CodecSet, game_root: &Path, install_root: &Path) -> Result<MapDrawing, AppError>
{
    // Without knowing what it was made from, a kept drawing could be an old one.
    let place = if source.is_kept { kept::Place::of(source, codecs, game_root, install_root) } else { None };
    if let Some(drawing) = place.as_ref().and_then(kept::Place::read)
    {
        return Ok(drawing);
    }
    let drawing = codecs.map_drawing(&source.codec, install_root)?;
    let drawing = drawing.ok_or_else(|| return AppError::Usage(format!("codec `{}` gives none for this install", source.codec)))?;
    if let Some(place) = place
    {
        place.keep(&drawing);
    }
    return Ok(drawing);
}

/// Put the shapes on a picture of this size.
///
/// # Errors
///
/// When the package does not say how the game's coordinates lie on it.
pub fn placed_on(drawing: MapDrawing, source: &DrawingSource, [width, height]: [u32; 2]) -> Result<MapDrawing, AppError>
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
        let drawing = MapDrawing::flat(vec![corner(0.0, 0.0), corner(-1000.0, 1000.0), corner(500.0, -1000.0)], vec![[0, 1, 2]]);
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
