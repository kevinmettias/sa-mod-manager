//! All drawings in here are made up.

use super::*;

const RED: &str = "#d02030";
const RED_PARTS: [u8; 3] = [0xD0, 0x20, 0x30];

fn part(path: &str, width: Option<f32>, round: bool) -> PartSchema
{
    return PartSchema { path: path.to_string(), color: RED.to_string(), width, round };
}

fn drawn(path: &str, width: Option<f32>, round: bool) -> MapImage
{
    return IconDrawing::of(vec![part(path, width, round)]).expect("a drawing").picture();
}

/// The pixel at a place of the square of 16 by 16.
fn at(picture: &MapImage, across: f32, down: f32) -> [u8; 4]
{
    // cast: allow a made-up place on a small picture
    let [column, row] = [across, down].map(|place| return (place / SQUARE * SIDE as f32) as usize);
    let (pixels, _) = picture.rgba.as_chunks();
    return *pixels.get(row.saturating_mul(SIDE).saturating_add(column)).expect("a pixel of the picture");
}

fn solid([red, green, blue]: [u8; 3]) -> [u8; 4]
{
    return [red, green, blue, u8::MAX];
}

#[test]
fn an_outline_is_filled_and_has_a_black_rim_that_also_fills_its_hole()
{
    let picture = drawn("M 3 3 H 13 V 13 H 3 Z M 6 6 V 10 H 10 V 6 Z", None, false);
    assert_eq!(at(&picture, 4.5, 8.0), solid(RED_PARTS), "between the outline and the hole");
    assert_eq!(at(&picture, 8.0, 8.0), solid([0; 3]), "the middle of the hole");
    assert_eq!(at(&picture, 2.4, 8.0), solid([0; 3]), "the rim");
    assert_eq!(at(&picture, 1.0, 8.0), [0; 4], "what lies further out is left free");
    assert_eq!(at(&picture, 2.05, 2.05)[3], 0, "the rim is round at a corner");
}

#[test]
fn what_lines_enclose_is_black_even_where_no_rim_reaches()
{
    let picture = drawn("M 2 2 H 14 V 14 H 2 Z", Some(1.0), false);
    assert_eq!(at(&picture, 8.0, 8.0), solid([0; 3]));
    let open = drawn("M 2 14 V 2 H 14 V 14", Some(1.0), false);
    assert_eq!(at(&open, 8.0, 8.0), [0; 4], "one side is open");
}

#[test]
fn a_line_ends_flat_and_meets_in_a_point_unless_it_is_round()
{
    // Around the corner at the upper right, and beyond the end on the left.
    let [flat, round] = [false, true].map(|round| return drawn("M 4 4 H 12 V 12", Some(2.0), round));
    assert_eq!([at(&flat, 12.8, 3.2), at(&round, 12.8, 3.2)], [solid(RED_PARTS), solid([0; 3])]);
    assert_eq!([at(&flat, 3.5, 4.0), at(&round, 3.5, 4.0)], [solid([0; 3]), solid(RED_PARTS)]);
}

#[test]
fn a_round_line_of_no_length_is_a_dot()
{
    let picture = drawn("M 8 8 H 8", Some(4.0), true);
    assert_eq!([at(&picture, 9.6, 8.0), at(&picture, 8.0, 6.4)], [solid(RED_PARTS); 2]);
    assert_eq!(at(&picture, 9.6, 9.6), solid([0; 3]), "it has no corners");
}

#[test]
fn a_curve_ends_where_it_says_and_keeps_to_its_side()
{
    let picture = drawn("M 2 12 Q 8 0 14 12 Z", None, false);
    assert_eq!(at(&picture, 8.0, 6.3), solid(RED_PARTS), "it reaches half way to the point that draws it");
    assert_eq!(at(&picture, 8.0, 5.7), solid([0; 3]));
    let same = drawn("M 2 12 C 6 4 10 4 14 12 Z", None, false);
    assert_eq!(at(&same, 8.0, 6.3), solid(RED_PARTS), "the same curve with two such points");
}

#[test]
fn what_is_no_drawing_is_told()
{
    let reason = |parts: Vec<PartSchema>| return IconDrawing::of(parts).expect_err("no drawing");
    assert_eq!(reason(Vec::new()), "no parts");
    let named = PartSchema { color: "red".to_string(), ..part("M 1 1 H 2", None, false) };
    assert_eq!(reason(vec![named]), "the colour `red`, which is not one as `#d02030`");
    assert!(reason(vec![part("M 1 1 H 2", Some(0.0), false)]).contains("width"));
    for path in ["", "H 2", "1 2 L 3 4", "M 1 1 L 2", "M 1 1 A 2 2", "M 1 one", "M 1 1 Z 2"]
    {
        assert!(!reason(vec![part(path, None, false)]).is_empty(), "{path}");
    }
}

#[test]
fn only_a_small_picture_is_drawn_anew()
{
    let of_side = |side: u32| return MapImage { width: side, height: 8, rgba: Vec::new() };
    assert_eq!([16, 24, 32, 128].map(|side| return IconDrawing::stands_for(&of_side(side))), [true, true, false, false]);
}
