//! How the ground of a part of the map looks from afar: what is laid over it has to be
//! chosen by that. The same colour that is a breath over a light map is mud over a dark one.

use eframe::egui::{Color32, Rgba, vec2};
use super::MapPicture;
use super::super::area_part::AreaPart;

/// So many places of a part are looked at from side to side, and as many down.
const LOOKS: u8 = 24;

impl MapPicture
{
    /// The colour of the ground in these parts on average, or nothing where there is none.
    pub(crate) fn color_within(&self, parts: &[AreaPart]) -> Option<Color32>
    {
        let picture = self.levels.last()?;
        // cast: allow the sides of the smallest level
        let size = picture.size.map(|side| return side as f32);
        let step = |at: u8| return (f32::from(at) + 0.5) / f32::from(LOOKS);
        let mut sums = [0.0_f32; 3];
        let mut count = 0.0_f32;
        for part in parts
        {
            let looks = (0..LOOKS).flat_map(|down| return (0..LOOKS).map(move |right| return vec2(step(right), step(down))));
            for place in looks.map(|look| return part.bounds.lerp_inside(look)).filter(|place| return part.holds_place(*place))
            {
                // cast: allow a place in the smallest level
                let [column, row] = [place.x * size[0], place.y * size[1]].map(|place| return place.max(0.0) as usize);
                let index = row.checked_mul(picture.size[0]).and_then(|before| return before.checked_add(column));
                let color = (column < picture.size[0]).then_some(index).flatten().and_then(|index| return picture.pixels.get(index));
                let Some(color) = color else
                {
                    continue;
                };
                let light = Rgba::from(*color);
                for (sum, channel) in sums.iter_mut().zip([light.r(), light.g(), light.b()])
                {
                    *sum += channel;
                }
                count += 1.0;
            }
        }
        let [red, green, blue] = sums.map(|sum| return sum / count);
        return (count > 0.0).then(|| return Color32::from(Rgba::from_rgb(red, green, blue)));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::world_map::MapImage;
    use eframe::egui::pos2;

    #[test]
    fn the_ground_of_a_part_is_what_lies_in_it_alone()
    {
        // The left half is red, and the right one is blue.
        let rgba = (0..64 * 64).flat_map(|at| return if at % 64 < 32 { [200, 0, 0, 255] } else { [0, 0, 200, 255] }).collect();
        let picture = MapPicture::build(&MapImage { width: 64, height: 64, rgba }).expect("a picture");
        let part = |from: f32, to: f32| return AreaPart::new(vec![pos2(from, 0.1), pos2(to, 0.1), pos2(to, 0.9), pos2(from, 0.9)]).expect("an outline");
        assert_eq!(picture.color_within(&[part(0.0, 0.4)]), Some(Color32::from_rgb(200, 0, 0)));
        assert_eq!(picture.color_within(&[part(0.6, 1.0)]), Some(Color32::from_rgb(0, 0, 200)));
        let both = picture.color_within(&[part(0.0, 0.4), part(0.6, 1.0)]).expect("a colour");
        assert!(both.r() > 100 && both.r() == both.b(), "{both:?}");
        assert_eq!(picture.color_within(&[]), None);
    }
}
