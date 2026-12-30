//! How the map picture is coloured. A game draws its map to be looked at by
//! itself; under markers, names and a route it is a ground, and a calm one lets
//! them be seen first.

use eframe::egui::Color32;

/// How the picture's colours are changed before it is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MapLook
{
    /// As the game's files have it.
    #[default]
    Original,
    /// Dim and dull, for the dark window.
    CalmDark,
    /// Pale and dull, for the light one.
    CalmLight,
}

/// How bright each channel looks, as the standard of high-definition video
/// weighs them.
const BRIGHTNESS: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// One grading. Every colour keeps its hue: it is pulled towards the grey that
/// is as bright, then its range is narrowed and laid on a tone of the window.
/// The fragment shader applies the same formula to the tiles, on the gamma-encoded
/// channels of their texture, so a picture keeps its pixels on the card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Grading
{
    /// Whether a grading is applied at all: the picture stays as the game's files have it.
    pub(crate) is_graded: bool,
    /// How much of the colourfulness stays.
    pub(crate) color: f32,
    /// How much of the difference between black and white stays.
    pub(crate) contrast: f32,
    /// What black becomes.
    pub(crate) tone: [f32; 3],
}

const DARK: Grading = Grading { is_graded: true, color: 0.72, contrast: 0.43, tone: [18.0, 23.0, 31.0] };
const LIGHT: Grading = Grading { is_graded: true, color: 0.60, contrast: 0.42, tone: [142.0, 147.0, 154.0] };

impl MapLook
{
    pub(crate) fn of(is_dimmed: bool, is_dark: bool) -> Self
    {
        return match (is_dimmed, is_dark)
        {
            (false, _) => Self::Original,
            (true, true) => Self::CalmDark,
            (true, false) => Self::CalmLight,
        };
    }

    /// The grading of this look for the shader that draws the tiles.
    pub(crate) fn grading(self) -> Grading
    {
        return match self
        {
            Self::Original => Grading { is_graded: false, color: 1.0, contrast: 1.0, tone: [0.0; 3] },
            Self::CalmDark => DARK,
            Self::CalmLight => LIGHT,
        };
    }

    /// The colour as this look shows it.
    pub(crate) fn graded(self, color: Color32) -> Color32
    {
        let grading = match self
        {
            Self::Original => return color,
            Self::CalmDark => DARK,
            Self::CalmLight => LIGHT,
        };
        let channels = [color.r(), color.g(), color.b()].map(f32::from);
        let grey: f32 = channels.iter().zip(BRIGHTNESS).map(|(channel, weight)| return channel * weight).sum();
        // What is see-through is stored with its colours already dimmed, and so is the tone added to it.
        let cover = f32::from(color.a()) / f32::from(u8::MAX);
        let mut graded = channels.iter().zip(grading.tone).map(|(channel, tone)| {
            let dull = grey + (channel - grey) * grading.color;
            // cast: allow the value is held between 0 and 255 just before
            return (tone * cover + dull * grading.contrast).round().clamp(0.0, 255.0) as u8;
        });
        let mut next = || return graded.next().unwrap_or_default();
        return Color32::from_rgba_premultiplied(next(), next(), next(), color.a());
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn spread(color: Color32) -> u8
    {
        let channels = [color.r(), color.g(), color.b()];
        return channels.iter().max().expect("three channels").abs_diff(*channels.iter().min().expect("three channels"));
    }

    #[test]
    fn a_calm_picture_leaves_the_brightest_and_the_dullest_to_the_markers()
    {
        for (look, is_dark) in [(MapLook::CalmDark, true), (MapLook::CalmLight, false)]
        {
            assert_eq!(MapLook::of(true, is_dark), look);
            let (black, white) = (look.graded(Color32::BLACK), look.graded(Color32::WHITE));
            assert!(white.g().abs_diff(black.g()) < 140, "{look:?} narrows the range");
            assert!(white.g() > black.g(), "{look:?} keeps bright things brighter");
            let grass = Color32::from_rgb(57, 98, 36);
            assert!(spread(look.graded(grass)) < spread(grass), "{look:?} is duller");
            assert!(look.graded(grass).g() > look.graded(grass).b(), "and grass is still green");
        }
        assert!(MapLook::CalmDark.graded(Color32::WHITE).g() < 170);
        assert!(MapLook::CalmLight.graded(Color32::BLACK).g() > 130);
    }

    #[test]
    fn a_grading_for_the_shader_names_the_same_constants_as_the_one_on_the_cpu()
    {
        assert!(!MapLook::Original.grading().is_graded);
        for (look, constants) in [(MapLook::CalmDark, DARK), (MapLook::CalmLight, LIGHT)]
        {
            let grading = look.grading();
            assert!(grading.is_graded);
            assert_eq!((grading.color, grading.contrast, grading.tone), (constants.color, constants.contrast, constants.tone));
        }
    }

    #[test]
    fn the_games_own_colours_and_what_is_see_through_stay()
    {
        let sea = Color32::from_rgb(115, 139, 178);
        assert_eq!(MapLook::of(false, true).graded(sea), sea);
        assert_eq!(MapLook::CalmDark.graded(Color32::TRANSPARENT), Color32::TRANSPARENT);
    }
}
