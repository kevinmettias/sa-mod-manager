//! A map that the game has as shapes, painted into the picture's pixels.

use eframe::egui::{Color32, ColorImage};

use super::super::map_enlarged::PixelArea;
use crate::capabilities::world_map::drawing::{Painting, PictureArea, PlacedDrawing};

/// Paint the drawing over the picture it belongs to, some rows on each thread.
pub(super) fn paint_over(picture: &mut ColorImage, drawing: &PlacedDrawing)
{
    let width = picture.width().max(1);
    // Half the processors at most: the map may be painted while a game is running.
    let threads = std::thread::available_parallelism().map_or(1, usize::from).div_ceil(2);
    let rows = picture.height().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (index, strip) in picture.pixels.chunks_mut(width.saturating_mul(rows)).enumerate()
        {
            scope.spawn(move || {
                // cast: allow the sides of a picture are far below what an f32 holds exactly
                let top = index.saturating_mul(rows) as f32;
                let area = PictureArea { left: 0.0, top, width, height: strip.len().div_euclid(width), scale: 1.0 };
                lay_over(strip, &drawing.paint(area));
            });
        }
    });
}

/// A part of the picture, doubled in size `times` times. `ground` is asked for only
/// where the drawing leaves something open.
pub(super) fn part(drawing: &PlacedDrawing, area: PixelArea, times: u32, ground: impl FnOnce() -> Option<ColorImage>) -> Option<ColorImage>
{
    let size = [usize::try_from(area.width).ok()?, usize::try_from(area.height).ok()?];
    // cast: allow the sides of a map at its largest are below what an f32 holds exactly
    let place = PictureArea { left: area.left as f32, top: area.top as f32, width: size[0], height: size[1], scale: 2.0_f32.powi(i32::try_from(times).ok()?) };
    let painting = drawing.paint(place);
    let mut image = if painting.is_full { ColorImage::new(size, Color32::TRANSPARENT) } else { ground()? };
    lay_over(&mut image.pixels, &painting);
    return Some(image);
}

/// Put what is painted over the ground, as far as it covers it.
fn lay_over(ground: &mut [Color32], painting: &Painting)
{
    for (pixel, [red, green, blue, covered]) in ground.iter_mut().zip(&painting.pixels)
    {
        let open = u16::from(u8::MAX.saturating_sub(*covered));
        let left = |channel: u8| return u8::try_from(u16::from(channel).saturating_mul(open).saturating_add(127) / 255).unwrap_or(u8::MAX);
        let [under_red, under_green, under_blue, under_covered] = pixel.to_array().map(left);
        *pixel = Color32::from_rgba_premultiplied(
            red.saturating_add(under_red),
            green.saturating_add(under_green),
            blue.saturating_add(under_blue),
            covered.saturating_add(under_covered),
        );
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::{ENLARGED_LEVELS, MapPicture};
    use crate::capabilities::world_map::MapImage;
    use crate::capabilities::world_map::drawing::{Corner, MapDrawing};

    const SEA: [u8; 4] = [60, 80, 90, 255];
    const ROAD: Color32 = Color32::from_rgb(180, 180, 180);

    /// A sea of 64 by 64 pixels with a slanted road of shapes across its left half.
    fn island() -> (MapImage, MapDrawing)
    {
        let corner = |x: f32, y: f32| return Corner { place: [x, y], color: [180, 180, 180] };
        let corners = vec![corner(4.0, 0.0), corner(10.0, 0.0), corner(20.0, 64.0), corner(26.0, 64.0)];
        let drawing = MapDrawing::flat(corners, vec![[0, 1, 2], [2, 1, 3]]);
        return (MapImage { width: 64, height: 64, rgba: SEA.repeat(64 * 64) }, drawing);
    }

    #[test]
    fn a_map_with_shapes_is_as_sharp_from_close_by_as_from_afar()
    {
        let (image, drawing) = island();
        let picture = MapPicture::build_drawn(&image, Some(drawing)).expect("a picture");
        let ground = Color32::from_rgb(60, 80, 90);
        // At thirty-two times the size a row crosses the edge within a pixel or two.
        let (_, tile) = picture.tile(picture.finest(), 0, 1).expect("a tile");
        let row: Vec<Color32> = tile.pixels.iter().skip(tile.width() * 200).take(tile.width()).copied().collect();
        let between = row.iter().filter(|pixel| return **pixel != ground && **pixel != ROAD).count();
        assert!(row.contains(&ROAD) && row.contains(&ground));
        assert!(between <= 4, "{between} pixels are neither the road nor the sea");
        // The picture itself has the road too, not only what is enlarged.
        let (_, own) = picture.tile(ENLARGED_LEVELS, 0, 0).expect("the picture");
        assert_eq!(own.pixels.get(own.width() * 33 + 1 + 15), Some(&ROAD));
        assert_eq!(own.pixels.get(own.width() * 33 + 1 + 50), Some(&ground));
    }

    #[test]
    fn a_map_of_pixels_is_not_looked_at_as_closely_as_one_of_shapes()
    {
        let (image, drawing) = island();
        let pixels = MapPicture::build(&image).expect("a picture");
        let shapes = MapPicture::build_drawn(&image, Some(drawing)).expect("a picture");
        let finest = (ENLARGED_LEVELS - 3, ENLARGED_LEVELS - 5);
        assert_eq!((pixels.finest(), shapes.finest()), finest);
        assert_eq!((pixels.level_for(500.0), shapes.level_for(500.0)), finest);
        assert_eq!((pixels.level_for(1.0), shapes.level_for(1.0)), (ENLARGED_LEVELS, ENLARGED_LEVELS));
        assert_eq!((pixels.longest_side(), shapes.longest_side()), (512, 2048));
        assert!(pixels.closest_pixel() < shapes.closest_pixel());
    }
}
