use super::*;

const GREY: [u8; 3] = [180, 180, 180];
const DARK: [u8; 3] = [29, 30, 31];

fn corner(x: f32, y: f32, color: [u8; 3]) -> Corner
{
    return Corner { place: [x, y], color };
}

/// A rectangle out of two triangles that share its diagonal.
fn rectangle(drawing: &mut MapDrawing, [left, top, right, bottom]: [f32; 4], color: [u8; 3])
{
    let first = u32::try_from(drawing.corners.len()).expect("few corners");
    drawing.corners.extend([corner(left, top, color), corner(right, top, color), corner(left, bottom, color), corner(right, bottom, color)]);
    let [second, third, fourth] = [1, 2, 3].map(|after| return first.saturating_add(after));
    drawing.triangles.extend([[first, second, third], [third, second, fourth]]);
}

fn area(width: usize, height: usize, scale: f32) -> PictureArea
{
    return PictureArea { left: 0.0, top: 0.0, width, height, scale };
}

#[test]
fn a_drawing_comes_back_from_its_bytes()
{
    let mut drawing = MapDrawing::default();
    rectangle(&mut drawing, [-4.5, 0.25, 100.0, 8.0], GREY);
    rectangle(&mut drawing, [0.0, 0.0, 1.0, 1.0], DARK);
    assert_eq!(MapDrawing::from_bytes(&drawing.to_bytes()), Ok(drawing));
}

#[test]
fn bytes_that_are_no_drawing_are_refused()
{
    let mut drawing = MapDrawing::default();
    rectangle(&mut drawing, [0.0, 0.0, 1.0, 1.0], GREY);
    let bytes = drawing.to_bytes();
    let refused = |bytes: &[u8]| return MapDrawing::from_bytes(bytes).expect_err("refused");
    for length in [0, 3, 20, bytes.len() - 1]
    {
        assert!(refused(bytes.get(..length).expect("a part")).contains("cut short"), "{length} bytes");
    }
    assert!(refused(&MapDrawing::default().to_bytes()).contains("no triangles"));
    let mut astray = drawing.clone();
    astray.triangles.push([0, 1, 4]);
    assert!(refused(&astray.to_bytes()).contains("not there"));
    drawing.corners.push(corner(f32::NAN, 0.0, GREY));
    assert!(refused(&drawing.to_bytes()).contains("nowhere"));
}

#[test]
fn an_edge_between_two_pixels_is_steep_and_one_within_a_pixel_is_smooth()
{
    let mut drawing = MapDrawing::default();
    rectangle(&mut drawing, [0.0, 0.0, 8.0, 8.0], DARK);
    rectangle(&mut drawing, [1.0, 0.0, 2.5, 8.0], [221, 222, 223]);
    let painting = drawing.paint(area(4, 1, 1.0));
    assert!(painting.is_full);
    assert_eq!(painting.pixels, [[29, 30, 31, 255], [221, 222, 223, 255], [125, 126, 127, 255], [29, 30, 31, 255]]);
    // The same place at twice the size has no pixel left that is half of each.
    let closer = drawing.paint(PictureArea { left: 2.0, ..area(4, 1, 2.0) });
    assert_eq!(closer.pixels.iter().map(|pixel| return pixel[0]).collect::<Vec<_>>(), [221, 221, 221, 29]);
}

#[test]
fn triangles_that_touch_leave_no_seam_at_any_size()
{
    let mut drawing = MapDrawing::default();
    // A fan around a point that is on no grid.
    let middle = [31.37, 29.81];
    let rim: Vec<[f32; 2]> = (0..17u8).map(|step| return f32::from(step) * std::f32::consts::TAU / 17.0).map(|turn| return [32.0 + 90.0 * turn.cos(), 32.0 + 90.0 * turn.sin()]).collect();
    drawing.corners.push(corner(middle[0], middle[1], GREY));
    drawing.corners.extend(rim.iter().map(|[x, y]| return corner(*x, *y, GREY)));
    drawing.triangles.extend((0..17u32).map(|step| return [0, step.saturating_add(1), step.saturating_add(1).rem_euclid(17).saturating_add(1)]));
    for scale in [0.37, 1.0, 2.0, 7.3]
    {
        let painting = drawing.paint(area(64, 64, scale));
        let inside = |index: usize| return ((index % 64) as f32 / scale - 32.0).hypot((index / 64) as f32 / scale - 32.0) < 80.0;
        for (index, pixel) in painting.pixels.iter().enumerate().filter(|(index, _)| return inside(*index))
        {
            assert_eq!(*pixel, [180, 180, 180, 255], "pixel {index} at {scale}");
        }
    }
}

#[test]
fn parts_of_a_picture_fit_together()
{
    let mut drawing = MapDrawing::default();
    drawing.corners.extend([corner(3.2, 1.1, GREY), corner(90.7, 33.3, DARK), corner(20.4, 70.9, GREY)]);
    drawing.triangles.push([0, 1, 2]);
    let whole = drawing.paint(area(96, 80, 1.0));
    assert!(!whole.is_full);
    let part = drawing.paint(PictureArea { left: 40.0, top: 24.0, ..area(16, 40, 1.0) });
    for (index, pixel) in part.pixels.iter().enumerate()
    {
        let (column, row) = (index % 16 + 40, index / 16 + 24);
        assert_eq!(whole.pixels.get(row * 96 + column), Some(pixel), "{column}, {row}");
    }
}

#[test]
fn a_triangle_goes_over_from_colour_to_colour()
{
    let mut drawing = MapDrawing::default();
    drawing.corners.extend([corner(0.0, 0.0, [0, 100, 200]), corner(100.0, 0.0, [200, 100, 0]), corner(0.0, 100.0, [0, 100, 200])]);
    drawing.triangles.push([0, 1, 2]);
    let painting = drawing.paint(area(100, 1, 1.0));
    let red = |column: usize| return painting.pixels.get(column).map(|pixel| return i32::from(pixel[0])).expect("a pixel");
    assert!((red(0) - 1).abs() <= 1 && (red(50) - 101).abs() <= 1 && red(90) > 175);
    assert!(painting.pixels.iter().take(90).all(|pixel| return pixel[1] == 100 && pixel[3] == 255));
}

#[test]
fn what_nothing_covers_is_left_empty()
{
    let mut drawing = MapDrawing::default();
    rectangle(&mut drawing, [0.0, 0.0, 1.5, 8.0], [200, 200, 200]);
    let painting = drawing.paint(area(3, 2, 1.0));
    assert!(!painting.is_full);
    assert_eq!(painting.pixels.first(), Some(&[200, 200, 200, 255]));
    assert_eq!(painting.pixels.get(1), Some(&[100, 100, 100, 128]), "half of it, and weighed by that");
    assert_eq!(painting.pixels.get(2), Some(&[0; 4]));
    assert_eq!(painting.pixels.len(), 6);
}

/// A rectangle at a height, or one that rises from its left to its right side.
fn roof(drawing: &mut MapDrawing, sides: [f32; 4], [left, right]: [f32; 2], color: [u8; 3])
{
    rectangle(drawing, sides, color);
    drawing.heights.extend([left, right, left, right]);
}

/// The first channel of each pixel.
fn reds(painting: &Painting) -> Vec<u8>
{
    return painting.pixels.iter().map(|[red, ..]| return *red).collect();
}

#[test]
fn the_higher_shape_is_seen_whichever_comes_first()
{
    let mut drawing = MapDrawing::default();
    roof(&mut drawing, [0.0, 0.0, 2.0, 1.0], [5.0, 5.0], GREY);
    roof(&mut drawing, [0.0, 0.0, 4.0, 1.0], [0.0, 0.0], DARK);
    assert_eq!(reds(&drawing.paint(area(4, 1, 1.0))), [180, 180, 29, 29]);
    // Without heights the later one covers the earlier one.
    let flat = MapDrawing::flat(drawing.corners.clone(), drawing.triangles.clone());
    assert_eq!(reds(&flat.paint(area(4, 1, 1.0))), [29; 4]);
    // A ramp comes out of the ground where it is higher than that.
    roof(&mut drawing, [0.0, 0.0, 4.0, 1.0], [-6.0, 2.0], [90, 90, 90]);
    assert_eq!(reds(&drawing.paint(area(4, 1, 1.0))), [180, 180, 29, 90]);
}

#[test]
fn heights_come_back_from_the_bytes_and_have_to_be_there()
{
    let mut drawing = MapDrawing::default();
    roof(&mut drawing, [0.0, 0.0, 1.0, 1.0], [-3.5, 8.0], GREY);
    let bytes = drawing.to_bytes();
    assert_eq!(MapDrawing::from_bytes(&bytes), Ok(drawing.clone()));
    let short = MapDrawing::from_bytes(bytes.get(..60).expect("a part")).expect_err("refused");
    assert!(short.contains("cut short"), "{short}");
    drawing.heights = vec![f32::INFINITY; 4];
    let nowhere = MapDrawing::from_bytes(&drawing.to_bytes()).expect_err("refused");
    assert!(nowhere.contains("nowhere"), "{nowhere}");
}

#[test]
fn drawings_are_joined_with_the_numbers_of_their_corners()
{
    let mut left = MapDrawing::default();
    roof(&mut left, [0.0, 0.0, 1.0, 1.0], [1.0, 1.0], GREY);
    let mut right = MapDrawing::default();
    roof(&mut right, [1.0, 0.0, 2.0, 1.0], [1.0, 1.0], DARK);
    let whole = MapDrawing::joined(vec![left.clone(), MapDrawing::default(), right.clone()]);
    assert_eq!(reds(&whole.paint(area(2, 1, 1.0))), [180, 29]);
    assert!(whole.has_heights());
    right.heights.clear();
    assert!(!MapDrawing::joined(vec![left, right]).has_heights());
    assert_eq!(MapDrawing::joined(Vec::new()), MapDrawing::default());
}

#[test]
fn what_nobody_sees_from_above_is_left_out()
{
    let mut drawing = MapDrawing::default();
    roof(&mut drawing, [0.0, 0.0, 10.0, 10.0], [0.0, 0.0], DARK);
    // The floors of a house, its roof, and a chimney that is a speck.
    for floor in [3.0, 6.0]
    {
        roof(&mut drawing, [2.0, 2.0, 5.0, 5.0], [floor, floor], [1, 2, 3]);
    }
    roof(&mut drawing, [2.0, 2.0, 5.0, 5.0], [9.0, 9.0], GREY);
    roof(&mut drawing, [3.0, 3.0, 3.1, 3.1], [12.0, 12.0], [250, 0, 0]);
    let seen = drawing.clone().seen_from_above(0.25);
    let mut colors: Vec<[u8; 3]> = seen.corners.iter().map(|corner| return corner.color).collect();
    colors.sort_unstable();
    colors.dedup();
    assert_eq!(colors, [DARK, GREY]);
    assert_eq!((seen.triangles.len(), seen.corners.len(), seen.heights.len()), (4, 8, 8));
    // Without heights nothing says what lies over what.
    let flat = MapDrawing::flat(drawing.corners, drawing.triangles);
    assert_eq!(flat.clone().seen_from_above(0.25), flat);
}

#[test]
fn a_part_looks_the_same_when_only_its_own_triangles_are_looked_at()
{
    let mut drawing = MapDrawing::default();
    rectangle(&mut drawing, [0.0, 0.0, 400.0, 300.0], DARK);
    for step in 0..60u8
    {
        let at = f32::from(step) * 6.5;
        rectangle(&mut drawing, [at, at * 0.7, at + 9.0, at * 0.7 + 4.0], [step.saturating_mul(4), 0, 200]);
    }
    let placed = PlacedDrawing::new(drawing.clone());
    let everywhere = (-1i8..8).flat_map(|row| return (-1i8..8).map(move |column| return [f32::from(column), f32::from(row)]));
    for [column, row] in everywhere
    {
        let part = PictureArea { left: column * 64.0, top: row * 48.0, width: 64, height: 48, scale: 1.25 };
        assert_eq!(placed.paint(part), drawing.paint(part), "the part {column}, {row}");
    }
    assert_eq!(PlacedDrawing::default().paint(area(1, 1, 1.0)).pixels, [[0; 4]]);
}
