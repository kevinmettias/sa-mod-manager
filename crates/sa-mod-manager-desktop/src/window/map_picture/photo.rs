//! The world of the game seen from above, as a picture of the map.

use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{Color32, ColorImage};

use crate::capabilities::world_map::satellite::{Piece, Pyramid, Satellite, TilePlace};

pub(super) struct Photo
{
    satellite: Satellite,
    /// The finest level whose tiles are there already and only have to be read.
    ready: usize,
    /// The smallest size, which is one tile with its border: it is always there.
    smallest: ColorImage,
    /// The same without the border.
    whole: ColorImage,
    /// The world could not be read any more, so nothing new can be painted from it.
    is_blunt: AtomicBool,
}

impl Photo
{
    pub(super) fn of(satellite: Satellite) -> Result<Self, String>
    {
        let place = TilePlace { level: satellite.pyramid().coarsest(), column: 0, row: 0 };
        let tile = satellite.tile(place).map_err(|reason| return reason.to_string())?;
        let smallest = image(&tile.ok_or("The satellite view has no picture")?);
        let whole = without_border(&smallest);
        let ready = satellite.whole_level();
        return Ok(Self { satellite, ready, smallest, whole, is_blunt: AtomicBool::new(false) });
    }

    pub(super) fn whole(&self) -> &ColorImage
    {
        return &self.whole;
    }

    pub(super) fn pyramid(&self) -> &Pyramid
    {
        return self.satellite.pyramid();
    }

    /// The finest level whose tiles are there already and only have to be read.
    pub(super) fn ready_level(&self) -> usize
    {
        return self.ready;
    }

    pub(super) fn has_saved_tile(&self, place: TilePlace) -> bool
    {
        return self.satellite.has_saved_tile(place);
    }

    pub(super) fn saved_tile(&self, place: TilePlace) -> Option<([usize; 2], ColorImage)>
    {
        let tile = self.satellite.saved_tile(place)?;
        return Some(([tile.width.checked_sub(2)?, tile.height.checked_sub(2)?], image(&tile)));
    }

    /// Failure off screen should never disable detail for the visible picture.
    pub(super) fn ahead(&self, place: TilePlace) -> Option<([usize; 2], ColorImage)>
    {
        let tile = self.satellite.tile(place).ok()??;
        return Some(([tile.width.checked_sub(2)?, tile.height.checked_sub(2)?], image(&tile)));
    }

    pub(super) fn is_blunt(&self) -> bool
    {
        return self.is_blunt.load(Ordering::Relaxed);
    }

    pub(super) fn finest(&self) -> usize
    {
        return if self.is_blunt() { self.ready } else { self.pyramid().finest() };
    }

    pub(super) fn rest(&self)
    {
        self.satellite.rest();
    }

    /// One tile with its border for a picture that is written away. A place that cannot be
    /// painted is an error there, and no empty spot.
    pub(super) fn passing_tile(&self, place: TilePlace) -> Result<Option<ColorImage>, String>
    {
        if place.level == self.pyramid().coarsest()
        {
            return Ok((place.column == 0 && place.row == 0).then(|| return self.smallest.clone()));
        }
        return self.satellite.passing_tile(place).map(|tile| return tile.as_ref().map(image)).map_err(|reason| return reason.to_string());
    }

    /// One tile and its size without the border, `None` for a place outside.
    pub(super) fn tile(&self, place: TilePlace) -> Option<([usize; 2], ColorImage)>
    {
        let own = |image: &ColorImage| return image.size.map(|side| return side.saturating_sub(2));
        if place.level == self.pyramid().coarsest()
        {
            return (place.column == 0 && place.row == 0).then(|| return (own(&self.smallest), self.smallest.clone()));
        }
        let tile = self.satellite.tile(place).unwrap_or_else(|_| {
            self.is_blunt.store(true, Ordering::Relaxed);
            // What was painted before is shown larger from now on; until then the place is empty.
            return Some(Piece { width: 3, height: 3, points: vec![[0; 3]; 9] });
        });
        let image = image(&tile?);
        return Some((own(&image), image));
    }
}

fn image(piece: &Piece) -> ColorImage
{
    let pixels = piece.points.iter().map(|[red, green, blue]| return Color32::from_rgb(*red, *green, *blue)).collect();
    return ColorImage { size: [piece.width, piece.height], pixels };
}

fn without_border(image: &ColorImage) -> ColorImage
{
    let [width, height] = image.size.map(|side| return side.saturating_sub(2));
    let rows = image.pixels.chunks(image.width().max(1)).skip(1).take(height);
    let pixels = rows.flat_map(|row| return row.iter().skip(1).take(width).copied()).collect();
    return ColorImage { size: [width, height], pixels };
}
