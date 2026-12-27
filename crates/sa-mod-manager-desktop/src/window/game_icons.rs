//! The icons that a game draws on its own map, sharp at every size. They are read
//! from the user's game, tiny as they often are, redrawn beside the window, and
//! then wait on the graphics card. Whoever paints a mark asks for them by name, and
//! has a symbol ready for when there is none.

mod fitted;
mod redrawn;
mod sheet;

use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use crate::capabilities::world_map::MapImage;
use fitted::{CELL, INNER};
use sheet::{CELL_SIDES, IconPlace, IconSheet};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Weak};

type NamedIcons = BTreeMap<String, MapImage>;

/// The icons that can be painted, kept in the window's own store.
#[derive(Clone)]
struct ReadyIcons
{
    places: Arc<BTreeMap<String, IconPlace>>,
    /// The sheet in each size, the largest first.
    sheets: [egui::TextureHandle; CELL_SIDES.len()],
}

fn store() -> egui::Id
{
    return egui::Id::new("icons-of-the-game");
}

/// Gets the icons of the game that is shown ready.
#[derive(Default)]
pub(crate) struct GameIcons
{
    icons: Weak<NamedIcons>,
    arriving: Option<Receiver<IconSheet>>,
}

impl GameIcons
{
    /// Show the icons of this game from now on, or none when there are none. They
    /// are redrawn beside the window; until they are there the symbols stand in.
    pub(crate) fn begin(&mut self, context: &egui::Context, icons: &Arc<NamedIcons>)
    {
        if self.icons.as_ptr() != Arc::as_ptr(icons)
        {
            context.data_mut(|data| data.remove::<ReadyIcons>(store()));
            *self = Self { icons: Arc::downgrade(icons), arriving: None };
            if !icons.is_empty()
            {
                self.arriving = Some(redrawn_beside(context, icons));
            }
        }
        match self.arriving.as_ref().map(Receiver::try_recv)
        {
            Some(Ok(sheet)) =>
            {
                self.arriving = None;
                let sheets = sheet.sizes.map(|image| return context.load_texture("game-icons", image, egui::TextureOptions::LINEAR));
                let ready = ReadyIcons { places: Arc::new(sheet.places), sheets };
                context.data_mut(|data| data.insert_temp(store(), ready));
            }
            Some(Err(TryRecvError::Disconnected)) => self.arriving = None,
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }

    /// Whether icons are still being redrawn.
    pub(crate) fn is_waiting(&self) -> bool
    {
        return self.arriving.is_some();
    }
}

fn redrawn_beside(context: &egui::Context, icons: &Arc<NamedIcons>) -> Receiver<IconSheet>
{
    let (painter, painted) = channel();
    let (icons, context) = (Arc::clone(icons), context.clone());
    std::thread::spawn(move || {
        // Nobody listens any more when another game is shown by now.
        if painter.send(IconSheet::of(&icons)).is_ok()
        {
            context.request_repaint();
        }
    });
    return painted;
}

/// One icon, ready to be painted.
#[derive(Clone, Copy)]
pub(crate) struct GameIcon
{
    sheets: [egui::TextureId; CELL_SIDES.len()],
    place: IconPlace,
}

impl GameIcon
{
    /// The icon that the shown game has under this name.
    pub(crate) fn named(context: &egui::Context, name: &str) -> Option<Self>
    {
        return context.data(|data| {
            let ready = data.get_temp::<ReadyIcons>(store())?;
            let place = *ready.places.get(name)?;
            return Some(Self { sheets: ready.sheets.each_ref().map(egui::TextureHandle::id), place });
        });
    }

    /// Paint the icon with its longer side this long. A dull one is for what cannot be
    /// done yet.
    pub(crate) fn paint(self, painter: &egui::Painter, center: Pos2, side: f32, is_dull: bool)
    {
        // cast: allow the sides of a cell are small
        let whole = side * CELL as f32 / INNER as f32;
        let [large, middle, small] = self.sheets;
        let sheet = match sheet_for(whole * painter.ctx().pixels_per_point())
        {
            0 => large,
            1 => middle,
            _ => small,
        };
        let part = if is_dull { self.place.dull } else { self.place.bright };
        painter.image(sheet, Rect::from_center_size(center, Vec2::splat(whole)), part, Color32::WHITE);
    }
}

/// The smallest sheet whose cells have at least so many pixels on a side.
fn sheet_for(pixels: f32) -> usize
{
    // cast: allow the sides of a cell are small
    return CELL_SIDES.iter().rposition(|side| return *side as f32 >= pixels).unwrap_or(0);
}

/// A window that has these made-up icons already: each a square of one colour.
#[cfg(test)]
pub(crate) fn context_with_icons(names: &[&str]) -> egui::Context
{
    let context = egui::Context::default();
    let square = MapImage { width: 8, height: 8, rgba: [250, 180, 30, 255].repeat(64) };
    let named: NamedIcons = names.iter().map(|name| return ((*name).to_owned(), square.clone())).collect();
    let sheet = IconSheet::of(&named);
    let sheets = sheet.sizes.map(|image| return context.load_texture("game-icons", image, egui::TextureOptions::LINEAR));
    context.data_mut(|data| data.insert_temp(store(), ReadyIcons { places: Arc::new(sheet.places), sheets }));
    return context;
}

#[cfg(test)]
mod tests;
