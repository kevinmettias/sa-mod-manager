//! The icons that a game draws on its own map, sharp at every size. They are read
//! from the user's game, tiny as they often are, redrawn beside the window, and
//! then wait on the graphics card. Whoever paints a mark asks for them by name, and
//! has a symbol ready for when there is none.

mod fitted;
mod redrawn;
mod sheet;

use eframe::egui::{self, Color32, Pos2, Rect, Vec2};
use super::{BTreeMap, Path, PathBuf};
use crate::capabilities::package_store::platform_packages;
use crate::capabilities::world_map::MapImage;
use crate::capabilities::world_map::icons::{IconsSpec, read_icons};
use crate::prelude::log_warn;
use fitted::{CELL, INNER};
use sheet::{CELL_SIDES, IconPlace, IconSheet};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

type NamedIcons = BTreeMap<String, MapImage>;
type ReadIcons = fn(&IconSource) -> Result<NamedIcons, String>;

/// Which icons a package names for its game, and where they are read from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct IconSource
{
    package_id: String,
    /// The game folder as its mods leave it.
    files_root: PathBuf,
    spec: IconsSpec,
}

impl IconSource
{
    /// Nothing when the package names no icons.
    pub(super) fn of(package_id: &str, files_root: &Path, spec: Option<&IconsSpec>) -> Option<Arc<Self>>
    {
        let spec = spec?.clone();
        return Some(Arc::new(Self { package_id: package_id.to_string(), files_root: files_root.to_path_buf(), spec }));
    }

    pub(crate) fn of_category(&self, id: &str) -> Option<&str>
    {
        return self.spec.categories.get(id).map(String::as_str);
    }

    /// The icon of somebody who gives missions.
    pub(crate) fn of_person(&self, name: &str) -> Option<&str>
    {
        return self.spec.people.get(name).map(String::as_str);
    }

    /// The icon of one item: its own, that of the one who gives it, or that of its category.
    pub(crate) fn of_item(&self, category: &str, item: &str, person: Option<&str>) -> Option<&str>
    {
        return self.spec.icons_for(category, item, person).first().copied();
    }

    /// Every icon by its name, redrawn, in a square with an edge that sets it off from any ground.
    pub(crate) fn pictures(&self) -> Result<Vec<(String, egui::ColorImage)>, String>
    {
        return Ok(sheet::drawn_at_once(&self.read()?).into_iter().map(|(name, icon)| return (name, icon.bright)).collect());
    }

    fn read(&self) -> Result<NamedIcons, String>
    {
        let packages = platform_packages().ok_or("the package folders cannot be read")?;
        return read_icons(&self.spec, &packages.codecs_of(&self.package_id), &self.files_root).map_err(|err| return err.to_string());
    }
}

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
    game_root: PathBuf,
    source: Option<Arc<IconSource>>,
    arriving: Option<Receiver<IconSheet>>,
}

impl GameIcons
{
    /// Show the icons of the game in this folder from now on. Another game loses the
    /// ones before it at once: two games may give one name to different icons. While
    /// a save is being read `source` is not known, and what is there stays.
    pub(crate) fn follow(&mut self, context: &egui::Context, game_root: &Path, source: Option<&Arc<IconSource>>)
    {
        self.follow_with(IconSource::read, context, game_root, source);
    }

    fn follow_with(&mut self, read: ReadIcons, context: &egui::Context, game_root: &Path, source: Option<&Arc<IconSource>>)
    {
        if self.game_root != game_root
        {
            self.put_away(context);
            self.game_root = game_root.to_path_buf();
        }
        if let Some(source) = source.filter(|source| return self.source.as_ref() != Some(*source))
        {
            self.source = Some(Arc::clone(source));
            let source = Arc::clone(source);
            self.arriving = Some(redrawn_beside(context, move || return read(&source)));
        }
        self.take_arrived(context);
    }

    /// Show the symbols of the manager again.
    pub(crate) fn put_away(&mut self, context: &egui::Context)
    {
        if self.source.is_some()
        {
            context.data_mut(|data| data.remove::<ReadyIcons>(store()));
            *self = Self { game_root: std::mem::take(&mut self.game_root), ..Self::default() };
        }
    }

    /// Read them from the game's files again. The ones that are there stay until then.
    pub(crate) fn read_again(&mut self)
    {
        self.source = None;
    }

    fn take_arrived(&mut self, context: &egui::Context)
    {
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

    /// Whether icons are still being read and redrawn.
    pub(crate) fn is_waiting(&self) -> bool
    {
        return self.arriving.is_some();
    }
}

/// Read icons and redraw them beside the window; until they are there the symbols
/// stand in. Nothing arrives when there are none.
fn redrawn_beside(context: &egui::Context, read: impl FnOnce() -> Result<NamedIcons, String> + Send + 'static) -> Receiver<IconSheet>
{
    let (painter, painted) = channel();
    let context = context.clone();
    std::thread::spawn(move || match read()
    {
        Ok(icons) if icons.is_empty() => {}
        Ok(icons) =>
        {
            // Nobody listens any more when another game is shown by now.
            if painter.send(IconSheet::of(&icons)).is_ok()
            {
                context.request_repaint();
            }
        }
        Err(reason) => log_warn!("the icons of the game were not read: {reason}"),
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
