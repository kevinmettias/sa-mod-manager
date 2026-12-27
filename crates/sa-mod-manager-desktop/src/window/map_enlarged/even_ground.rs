//! Even ground without the smudges that a game's texture compression leaves on it.
//! Each pixel becomes the mean of those around it that are nearly of its colour,
//! so ground gets even and an edge stays where it is.

use super::{CHANNELS, Patch, PixelArea, count, steps};

/// What differs by no more than this in every colour is the same ground. It is the
/// strength of the smudges; a faint pattern that somebody drew is a little stronger.
const SAME_GROUND: f32 = 4.0;

/// How far around a pixel is looked, and how often.
const REACH: i32 = 2;
const PASSES: usize = 2;

/// How much wider than the calmed part the patch has to be on every side.
pub(super) const MARGIN: i32 = 4;

impl Patch
{
    /// The same part with even ground. Its sides see less of what is around them.
    pub(in crate::window) fn calmed(mut self) -> Self
    {
        for _ in 0..PASSES
        {
            self.colors = self.once_calmer();
        }
        return self;
    }

    fn once_calmer(&self) -> Vec<[f32; CHANNELS]>
    {
        let PixelArea { left, top, width, height } = self.area;
        let mut colors = Vec::with_capacity(count(self.area));
        for row in steps(top, height)
        {
            for column in steps(left, width)
            {
                colors.push(self.mean_of_ground(column, row));
            }
        }
        return colors;
    }

    fn mean_of_ground(&self, column: i32, row: i32) -> [f32; CHANNELS]
    {
        let own = self.color(column, row);
        let (mut sum, mut found) = ([0.0_f32; CHANNELS], 0.0_f32);
        for down in -REACH..=REACH
        {
            for across in -REACH..=REACH
            {
                let color = self.color(column.saturating_add(across), row.saturating_add(down));
                if color.iter().zip(own).all(|(channel, own)| return (channel - own).abs() <= SAME_GROUND)
                {
                    for (total, channel) in sum.iter_mut().zip(color)
                    {
                        *total += channel;
                    }
                    found += 1.0;
                }
            }
        }
        // The pixel itself is always among them.
        return sum.map(|total| return total / found.max(1.0));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::{Color32, ColorImage};

    /// How far the shades on a ground lie apart when spots on it differ by `strength`.
    fn spread(strength: u8) -> u8
    {
        let spots = [30_u8.saturating_add(strength), 30, 30];
        let pixels = spots.into_iter().cycle().flat_map(|shade| return std::iter::repeat_n(Color32::from_gray(shade), 4));
        let picture = ColorImage { size: [32, 32], pixels: pixels.take(32 * 32).collect() };
        let calm = Patch::cut(&picture, PixelArea { left: 0, top: 0, width: 32, height: 32 }).calmed().image();
        let middle = calm.pixels.iter().skip(32 * 16 + 8).take(16).map(|pixel| return pixel.r());
        return middle.clone().max().expect("a pixel").abs_diff(middle.min().expect("a pixel"));
    }

    #[test]
    fn smudges_go_and_a_faint_pattern_stays()
    {
        assert!(spread(3) <= 1, "a smudge of compression");
        assert_eq!(spread(8), 8, "the hatching of a lawn");
    }
}
