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
}

/// Has the pictures of the game that is open.
#[derive(Default)]
pub(crate) struct ArtShelf
{
    root: PathBuf,
    load: PanelLoad<ReadArt>,
    art: Option<Arc<GameArt>>,
}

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

    /// Whether it is known by now which pictures there are.
    pub(crate) fn has_looked(&self) -> bool
    {
        return self.art.is_some();
    }
}

impl GameArt
{
    fn ready(context: &egui::Context, read: ReadArt) -> Self
    {
        let load = |name: &str, picture: Option<ColorImage>| {
            return picture.map(|picture| return context.load_texture(name, picture, TextureOptions::LINEAR));
        };
        return Self { wide: load("game_art_wide", read.wide), name: load("game_art_name", read.name) };
    }

    /// Fill an area with the wide picture. It is cut where the shapes differ, never drawn
    /// out of shape. Returns whether there is one.
    pub(crate) fn paint_wide(&self, painter: &egui::Painter, area: Rect, corners: CornerRadius, strength: f32) -> bool
    {
        let Some(picture) = &self.wide else
        {
            return false;
        };
        let part = part_shown(picture.size_vec2(), area.size());
        let shape = egui::epaint::RectShape::filled(area, corners, Color32::WHITE.gamma_multiply(strength));
        painter.add(shape.with_texture(picture.id(), part));
        return true;
    }

    /// Draw the name into an area, as large as it goes, from the lower left corner on.
    /// Returns whether there is one.
    pub(crate) fn paint_name(&self, painter: &egui::Painter, area: Rect, strength: f32) -> bool
    {
        let Some(picture) = &self.name else
        {
            return false;
        };
        let size = picture.size_vec2();
        let scale = (area.width() / size.x).min(area.height() / size.y);
        let (width, height) = (size.x * scale, size.y * scale);
        let place = Rect::from_min_size(pos2(area.left(), area.bottom() - height), vec2(width, height));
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

/// Let one colour turn into another across an area, from the left or from above.
pub(crate) fn paint_fade(painter: &egui::Painter, area: Rect, [from, to]: [Color32; 2], is_downward: bool)
{
    let mut fade = egui::Mesh::default();
    let (above, below) = if is_downward { ([from, from], [to, to]) } else { ([from, to], [from, to]) };
    for (corner, color) in [area.left_top(), area.right_top(), area.left_bottom(), area.right_bottom()].into_iter().zip(above.into_iter().chain(below))
    {
        fade.colored_vertex(corner, color);
    }
    fade.add_triangle(0, 1, 2);
    fade.add_triangle(2, 1, 3);
    painter.add(fade);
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

fn at_most(picture: RgbaImage, widest: u32) -> RgbaImage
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

fn as_drawn(picture: &RgbaImage) -> ColorImage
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
        assert!(art.wide.is_none() && art.name.is_none() && shelf.has_looked());
    }
}
