#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::indexing_slicing)]

use super::*;
use super::super::map_look::MapLook;
use super::uniform::uniform_bytes;
use eframe::egui::pos2;

fn numbers(bytes: &[u8]) -> Vec<f32>
{
    return bytes.chunks_exact(4).map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])).collect();
}

fn batch(placed: Rect, level_size: [usize; 2], look: Grading, opacity: f32) -> TileBatch
{
    return TileBatch {
        area: placed,
        placed,
        level_size,
        look,
        opacity,
        run: 0,
        instances: Vec::new(),
    };
}

#[test]
fn the_picture_maps_onto_the_part_of_the_screen_that_is_drawn()
{
    let placed = Rect::from_min_size(pos2(100.0, 50.0), egui::vec2(500.0, 250.0));
    let screen = ScreenDescriptor { size_in_pixels: [2000, 1000], pixels_per_point: 2.0 };
    let drawn = batch(placed, [2000, 1000], MapLook::Original.grading(), 1.0);
    let values = numbers(&uniform_bytes(&drawn, &screen));
    // The viewport is the area in whole screen pixels: 1000 by 500 at twice the points.
    assert_eq!((values[0], values[1]), (1000.0, 500.0));
    // A pixel of the level is half a screen pixel; the level's corner is at the viewport's.
    assert_eq!((values[4], values[5]), (0.5, 0.5));
    assert_eq!((values[8], values[9]), (0.0, 0.0));
}

#[test]
fn a_part_of_the_picture_starts_where_the_viewport_starts()
{
    // The callback draws only the part in sight: the left of the picture lies before it.
    let placed = Rect::from_min_size(pos2(10.0, 20.0), egui::vec2(400.0, 200.0));
    let area = Rect::from_min_size(pos2(110.0, 70.0), egui::vec2(300.0, 150.0));
    let screen = ScreenDescriptor { size_in_pixels: [1000, 600], pixels_per_point: 1.0 };
    let mut drawn = batch(placed, [400, 200], MapLook::Original.grading(), 1.0);
    drawn.area = area;
    let values = numbers(&uniform_bytes(&drawn, &screen));
    assert_eq!((values[0], values[1]), (300.0, 150.0));
    assert_eq!((values[4], values[5]), (1.0, 1.0));
    // The picture's corner is 100 points left of and 50 above the viewport's.
    assert_eq!((values[8], values[9]), (-100.0, -50.0));
}

#[test]
fn the_viewport_and_the_grading_are_told_as_they_are()
{
    let placed = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(510.0, 510.0));
    let screen = ScreenDescriptor { size_in_pixels: [1200, 800], pixels_per_point: 1.0 };
    let look = MapLook::CalmDark.grading();
    let drawn = batch(placed, [510, 510], look, 0.42);
    let values = numbers(&uniform_bytes(&drawn, &screen));
    assert_eq!(&values[12..15], &look.tone);
    assert_eq!((values[16], values[17]), (look.color, look.contrast));
    assert_eq!((values[18], values[19]), (0.42, 1.0), "the opacity and that it is graded");
    let original = numbers(&uniform_bytes(&batch(placed, [510, 510], MapLook::Original.grading(), 1.0), &screen));
    assert_eq!((original[16], original[17], original[19]), (1.0, 1.0, 0.0), "nothing is graded");
    assert!(original[12..15].iter().all(|value| return *value == 0.0));
}

#[test]
fn an_instance_tells_where_its_tile_lies_and_which_layer_it_is()
{
    let uv = Rect::from_min_max(pos2(0.25, 0.5), pos2(0.75, 1.0));
    let tile = TilePlacement { layer: 7, uv };
    let instance = TileInstance::of([10.0, 20.0, 520.0, 530.0], tile, 0.5);
    assert_eq!(instance.floats(), [10.0, 20.0, 520.0, 530.0, 0.25, 0.5, 0.75, 1.0, 7.0, 0.5]);
}

#[test]
fn a_layer_holds_a_whole_tile_with_its_border()
{
    assert_eq!(LAYER_SIDE, TILE_SIDE + 2);
    assert_eq!(LAYER_SIDE, 512);
    let shader = include_str!("tiles.wgsl");
    assert_eq!(shader.matches("texture_2d_array<f32>").count(), TEXTURES as usize);
    assert!(shader.contains(&format!("const LAYERS_IN_ONE: i32 = {LAYERS_PER_TEXTURE};")));
    let across = (3840_usize * 2).div_ceil(TILE_SIDE) + 1;
    let down = (2160_usize * 2).div_ceil(TILE_SIDE) + 1;
    assert!(across * down <= LAYERS as usize);
    assert_eq!(LAYERS_PER_TEXTURE * TEXTURES, LAYERS);
}
