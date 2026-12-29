//! The pictures of a game that Steam's library shows: a very wide one without words, and the
//! name as it is drawn on the box. They are read from Steam's folder on this PC and stay
//! there. A game that has none is shown without.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use eframe::egui::{self, Color32, ColorImage, CornerRadius, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use image::imageops::{FilterType, crop_imm, resize};
use image::RgbaImage;
use super::panel_load::PanelLoad;
use crate::workspace::steam_play::{Picture, PictureKind, pictures_of_game};

/// No picture is kept wider than this. Steam's own are 1920 or twice that.
const WIDEST: u32 = 1920;
const WIDEST_NAME: u32 = 560;

/// Where the wide picture has what it shows, as a share of its sides. The left is kept
/// free for the name, and what is above matters more than what is below.
const FOCUS: Vec2 = vec2(0.62, 0.36);

/// Ink that is fainter than this is no part of the drawn name.
const FAINTEST: u8 = 12;

/// The pictures as they were read.
struct ReadArt
{
    wide: Option<ColorImage>,
    name: Option<ColorImage>,
}

/// The pictures of one game, ready to be drawn.
pub(crate) struct GameArt
{
    wide: Option<TextureHandle>,
    name: Option<TextureHandle>,
    /// The wide picture is dark: on a light card it would be a smear.
    pub(crate) is_dark: bool,
}

/// Has the pictures of the game that is open.
#[derive(Default)]
pub(crate) struct ArtShelf
{
    root: PathBuf,
    load: PanelLoad<ReadArt>,
    art: Option<Arc<GameArt>>,
}

/// Every so many pixels are looked at to tell whether a picture is dark, and below this it is.
const LOOKED_AT: usize = 37;
const DARK: f32 = 0.15;

/// The pictures of a game are read once.
const REVISION: u64 = 1;

impl ArtShelf
{
    /// The pictures of the game in this folder, once they were read.
    pub(crate) fn follow(&mut self, context: &egui::Context, root: &Path) -> Option<Arc<GameArt>>
    {
        if self.root != root
        {
            *self = Self { root: root.to_path_buf(), ..Self::default() };
        }
        if let Some(read) = self.load.take_finished()
        {
            self.art = read.ok().map(|read| return Arc::new(GameArt::ready(context, read)));
        }
        let root = root.to_path_buf();
        self.load.start_if_behind(context, REVISION, move || return Ok(read_art(&pictures_of_game(&root))));
        return self.art.clone();
    }

    /// Whether the pictures of a game are being read.
    pub(crate) fn is_loading(&self) -> bool
    {
        return self.load.is_running();
    }
}

impl GameArt
{
    fn ready(context: &egui::Context, read: ReadArt) -> Self
    {
        let load = |name: &str, picture: Option<ColorImage>| {
            return picture.map(|picture| return context.load_texture(name, picture, TextureOptions::LINEAR));
        };
        let is_dark = read.wide.as_ref().is_some_and(is_mostly_dark);
        return Self { wide: load("game_art_wide", read.wide), name: load("game_art_name", read.name), is_dark };
    }

    /// Pictures of one colour, for tests.
    #[cfg(test)]
    pub(crate) fn made_up(context: &egui::Context) -> Self
    {
        let plain = |size: [usize; 2]| return Some(ColorImage::new(size, Color32::RED));
        return Self::ready(context, ReadArt { wide: plain([192, 62]), name: plain([30, 20]) });
    }

    /// Fill an area with the wide picture. It is cut where the shapes differ, never drawn
    /// out of shape. Returns whether there is one.
    pub(crate) fn paint_wide(&self, painter: &egui::Painter, area: Rect, corners: CornerRadius, strength: f32) -> bool
    {
        let shape = self.wide_shape(area, corners, strength);
        let is_there = shape.is_some();
        painter.extend(shape);
        return is_there;
    }

    /// The same for what is drawn later than it lies: behind words that are laid out first.
    pub(crate) fn wide_shape(&self, area: Rect, corners: CornerRadius, strength: f32) -> Option<egui::Shape>
    {
        let picture = self.wide.as_ref()?;
        let part = part_shown(picture.size_vec2(), area.size());
        let shape = egui::epaint::RectShape::filled(area, corners, Color32::WHITE.gamma_multiply(strength));
        return Some(shape.with_texture(picture.id(), part).into());
    }

    /// How large the name is drawn in this much room.
    pub(crate) fn name_size(&self, room: Vec2) -> Option<Vec2>
    {
        let size = self.name.as_ref()?.size_vec2();
        let scale = (room.x / size.x).min(room.y / size.y);
        return Some(vec2(size.x * scale, size.y * scale));
    }

    /// Draw the name into an area, as large as it goes, from the lower left corner on.
    /// Returns whether there is one.
    pub(crate) fn paint_name(&self, painter: &egui::Painter, area: Rect, strength: f32) -> bool
    {
        let Some((picture, size)) = self.name.as_ref().zip(self.name_size(area.size())) else
        {
            return false;
        };
        let place = Rect::from_min_size(pos2(area.left(), area.bottom() - size.y), size);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(picture.id(), place, whole, Color32::WHITE.gamma_multiply(strength));
        return true;
    }
}

/// The part of a picture that fills an area of another shape, in shares of its sides.
fn part_shown(picture: Vec2, area: Vec2) -> Rect
{
    let is_empty = |size: Vec2| return size.x <= 0.0 || size.y <= 0.0;
    if is_empty(picture) || is_empty(area)
    {
        return Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    }
    // More than one where the area is wider than the picture is.
    let wider = (area.x / area.y) / (picture.x / picture.y);
    let (across, down) = (wider.min(1.0), wider.recip().min(1.0));
    let begin = |focus: f32, share: f32| return (focus - share / 2.0).clamp(0.0, 1.0 - share);
    return Rect::from_min_size(pos2(begin(FOCUS.x, across), begin(FOCUS.y, down)), vec2(across, down));
}

/// In so many steps a colour turns into another. It begins and ends slowly: an even change
/// has an edge that is seen where it begins.
const FADE_STEPS: u8 = 16;

/// Let one colour turn into another across an area, from the left or from above.
pub(crate) fn paint_fade(painter: &egui::Painter, area: Rect, colors: [Color32; 2], is_downward: bool)
{
    painter.add(fade_shape(area, colors, is_downward));
}

pub(crate) fn fade_shape(area: Rect, [from, to]: [Color32; 2], is_downward: bool) -> egui::Shape
{
    let mut fade = egui::Mesh::default();
    for step in 0..=FADE_STEPS
    {
        let share = f32::from(step) / f32::from(FADE_STEPS);
        let color = from.lerp_to_gamma(to, share * share * (3.0 - 2.0 * share));
        let (across, down) = (area.left() + area.width() * share, area.top() + area.height() * share);
        let ends = if is_downward { [pos2(area.left(), down), pos2(area.right(), down)] } else { [pos2(across, area.top()), pos2(across, area.bottom())] };
        for end in ends
        {
            fade.colored_vertex(end, color);
        }
        if step > 0
        {
            let first = u32::from(step).saturating_sub(1).saturating_mul(2);
            let [second, third, fourth] = [1, 2, 3].map(|further| return first.saturating_add(further));
            fade.add_triangle(first, second, third);
            fade.add_triangle(third, second, fourth);
        }
    }
    return fade.into();
}

/// Whether more of a picture is dark than not, told from a pixel here and there.
fn is_mostly_dark(picture: &ColorImage) -> bool
{
    let seen = || return picture.pixels.iter().step_by(LOOKED_AT);
    let dark = seen().filter(|pixel| return crate::theme::luminance(**pixel) < DARK).count();
    return dark.saturating_mul(2) > seen().count();
}

fn read_art(pictures: &[Picture]) -> ReadArt
{
    let read = |kind: PictureKind| {
        let picture = pictures.iter().find(|picture| return picture.kind == kind)?;
        return image::open(&picture.file).ok().map(|image| return image.to_rgba8());
    };
    return ReadArt {
        wide: read(PictureKind::Hero).map(|picture| return as_drawn(&at_most(picture, WIDEST))),
        name: read(PictureKind::Logo).and_then(|picture| return without_edges(&picture)).map(|picture| return as_drawn(&at_most(picture, WIDEST_NAME))),
    };
}

pub(super) fn at_most(picture: RgbaImage, widest: u32) -> RgbaImage
{
    let (width, height) = picture.dimensions();
    if width <= widest
    {
        return picture;
    }
    let lower = u64::from(height).saturating_mul(u64::from(widest)).checked_div(u64::from(width)).unwrap_or(1);
    return resize(&picture, widest, u32::try_from(lower).unwrap_or(1).max(1), FilterType::Triangle);
}

/// The drawn name lies somewhere on an empty sheet, which differs from game to game.
fn without_edges(picture: &RgbaImage) -> Option<RgbaImage>
{
    let inked = || return picture.enumerate_pixels().filter(|(_, _, pixel)| return pixel.0.last().is_some_and(|ink| return *ink > FAINTEST));
    let (left, right) = (inked().map(|(x, _, _)| return x).min()?, inked().map(|(x, _, _)| return x).max()?);
    let (top, bottom) = (inked().map(|(_, y, _)| return y).min()?, inked().map(|(_, y, _)| return y).max()?);
    let (width, height) = (right.saturating_sub(left).saturating_add(1), bottom.saturating_sub(top).saturating_add(1));
    return Some(crop_imm(picture, left, top, width, height).to_image());
}

pub(super) fn as_drawn(picture: &RgbaImage) -> ColorImage
{
    let size = [picture.width(), picture.height()].map(|side| return usize::try_from(side).unwrap_or(0));
    return ColorImage::from_rgba_unmultiplied(size, picture.as_raw());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use image::Rgba;

    #[test]
    fn a_picture_is_cut_to_the_shape_of_its_place_and_not_drawn_out_of_shape()
    {
        let picture = vec2(1920.0, 620.0);
        for area in [vec2(560.0, 180.0), vec2(900.0, 120.0), vec2(200.0, 400.0)]
        {
            let part = part_shown(picture, area);
            let shown = vec2(part.width() * picture.x, part.height() * picture.y);
            assert!((shown.x / shown.y - area.x / area.y).abs() < 0.01, "{area:?}: {part:?}");
            assert!(part.left() >= 0.0 && part.top() >= 0.0 && part.right() <= 1.001 && part.bottom() <= 1.001, "{part:?}");
        }
        let upright = part_shown(picture, vec2(200.0, 400.0));
        assert!(upright.left() < FOCUS.x && upright.right() > FOCUS.x, "what the picture is about stays in it");
    }

    #[test]
    fn a_fade_covers_its_area_and_goes_from_one_colour_to_the_other()
    {
        let area = Rect::from_min_size(pos2(10.0, 20.0), vec2(100.0, 40.0));
        for is_downward in [false, true]
        {
            let egui::Shape::Mesh(mesh) = fade_shape(area, [Color32::RED, Color32::BLUE], is_downward) else
            {
                panic!("a fade is a mesh");
            };
            assert!(mesh.is_valid());
            assert_eq!(mesh.calc_bounds(), area);
            assert_eq!(mesh.vertices.first().map(|vertex| return vertex.color), Some(Color32::RED));
            assert_eq!(mesh.vertices.last().map(|vertex| return vertex.color), Some(Color32::BLUE));
        }
    }

    #[test]
    fn an_area_without_a_size_breaks_nothing()
    {
        assert_eq!(part_shown(vec2(1920.0, 620.0), Vec2::ZERO).size(), vec2(1.0, 1.0));
    }

    #[test]
    fn the_name_is_taken_without_the_empty_sheet_around_it()
    {
        let mut sheet = RgbaImage::new(64, 36);
        for (x, y) in [(10, 5), (40, 20)]
        {
            sheet.put_pixel(x, y, Rgba([255, 255, 255, 255]));
        }
        sheet.put_pixel(63, 35, Rgba([255, 255, 255, 3]));
        let name = without_edges(&sheet).expect("something is drawn on it");
        assert_eq!(name.dimensions(), (31, 16));
        assert!(without_edges(&RgbaImage::new(8, 8)).is_none(), "nothing is no name");
    }

    #[test]
    fn a_picture_is_dark_when_most_of_it_is()
    {
        let two = |dark: usize, light: usize| {
            let row = std::iter::repeat_n(Color32::from_rgb(20, 24, 30), dark).chain(std::iter::repeat_n(Color32::from_rgb(220, 220, 210), light));
            let row: Vec<Color32> = row.collect();
            return ColorImage { size: [row.len(), 100], pixels: std::iter::repeat_n(row, 100).flatten().collect() };
        };
        assert!(is_mostly_dark(&two(70, 30)));
        assert!(!is_mostly_dark(&two(30, 70)));
        assert!(!is_mostly_dark(&two(0, 0)), "nothing is not dark");
    }

    #[test]
    fn a_larger_picture_keeps_its_shape_when_it_is_made_smaller()
    {
        assert_eq!(at_most(RgbaImage::new(400, 100), 200).dimensions(), (200, 50));
        assert_eq!(at_most(RgbaImage::new(120, 100), 200).dimensions(), (120, 100));
    }

    #[test]
    fn a_game_that_is_not_from_steam_has_no_pictures()
    {
        let context = egui::Context::default();
        let root = std::env::temp_dir().join("no-game-has-art-here");
        let mut shelf = ArtShelf::default();
        let started = std::time::Instant::now();
        let art = loop
        {
            if let Some(art) = shelf.follow(&context, &root)
            {
                break art;
            }
            assert!(started.elapsed() < std::time::Duration::from_secs(20), "it never answered");
            std::thread::sleep(std::time::Duration::from_millis(2));
        };
        assert!(art.wide.is_none() && art.name.is_none() && !shelf.is_loading());
    }
}
