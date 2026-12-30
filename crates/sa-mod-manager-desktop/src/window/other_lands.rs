//! The land of the other games on this computer, to compare with that of the open map. Their
//! maps are read one after the other beside the window, the first time that somebody
//! compares land, and what was measured is kept while the window is open.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};

use super::land_area::LandShape;
use super::map_panel::ShownMap;
use super::save_source::SaveSource;
use crate::capabilities::progress::ManualMarks;

/// A square metre as a part of a square kilometre.
#[cfg(test)]
const SQUARE_METRE: f64 = 1e-6;

/// Some land with its size in square kilometres and its shape.
#[derive(Debug)]
pub(crate) struct SizedLand
{
    pub(crate) name: String,
    pub(crate) size: f64,
    pub(crate) shape: LandShape,
}

/// The land of a game: all of it, and that of its cities and counties, the largest first.
#[derive(Debug)]
pub(crate) struct WorldLand
{
    pub(crate) whole: SizedLand,
    pub(crate) places: Vec<SizedLand>,
    /// Every district of the game that has ground on its map, to compare any one of them.
    pub(crate) districts: Vec<SizedLand>,
}

/// A place picked to be shown side by side with others, of this map or of another game.
#[derive(Clone, Debug)]
pub(crate) struct SidePick
{
    /// The other game, or none for this map.
    pub(crate) source: Option<usize>,
    pub(crate) name: String,
    pub(crate) shape: LandShape,
    /// Its land in square kilometres, where known.
    pub(crate) size: Option<f64>,
}

/// What is known of a game; nothing while its map is read.
#[derive(Clone, Debug)]
pub(crate) enum Measured
{
    NotYet,
    /// It has no map, or nobody says how large that is.
    Unknown,
    Known(Arc<WorldLand>),
}

#[derive(Clone, Debug)]
pub(crate) struct OtherGame
{
    pub(crate) name: String,
    root: PathBuf,
    pub(crate) land: Measured,
}

/// Which land lies over the open map: that of a game, or of one of its places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Laid
{
    pub(crate) game: usize,
    pub(crate) place: Option<usize>,
}

type Answer = (PathBuf, Option<WorldLand>);

#[derive(Default)]
pub(crate) struct OtherLands
{
    /// The game whose map is open, which these are compared with.
    beside: PathBuf,
    /// Whether the list of the card shows the other games, and not the places of this map.
    pub(crate) is_open: bool,
    pub(crate) games: Vec<OtherGame>,
    coming: Option<Receiver<Answer>>,
    /// What was measured since the window was opened.
    kept: BTreeMap<PathBuf, Measured>,
    pub(crate) laid: Option<Laid>,
    /// The name of a game or of one of its places to lay over the map once it is known.
    pub(crate) wanted: Option<String>,
    /// The stencil that is laid, on the graphics card.
    texture: Option<(Laid, TextureHandle)>,
    /// Whether the places are compared side by side instead of the lists.
    pub(crate) is_comparing: bool,
    /// The places picked to compare, in the order picked.
    pub(crate) picked: Vec<SidePick>,
    /// The other game whose places are unfolded in the side-by-side list.
    pub(crate) open_game: Option<usize>,
}

impl OtherLands
{
    /// Compare with these games, each by its name and folder. The open one is left out. Those
    /// that are not known yet are measured once somebody opens their list.
    pub(crate) fn follow(&mut self, context: &egui::Context, games: &[(String, PathBuf)], open: &Path)
    {
        let others = || return games.iter().filter(|(_, root)| return root != open);
        if self.beside != open || !self.games.iter().map(|game| return &game.root).eq(others().map(|(_, root)| return root))
        {
            self.beside = open.to_path_buf();
            (self.laid, self.coming, self.open_game) = (None, None, None);
            self.picked.clear();
            self.games = others().map(|(name, root)| {
                return OtherGame { name: name.clone(), root: root.clone(), land: self.kept.get(root).cloned().unwrap_or(Measured::NotYet) };
            })
            .collect();
        }
        if (self.is_open || self.is_comparing) && self.coming.is_none()
        {
            let left: Vec<PathBuf> = self.games.iter().filter(|game| return matches!(game.land, Measured::NotYet)).map(|game| return game.root.clone()).collect();
            self.coming = (!left.is_empty()).then(|| return measure(context, left));
        }
        self.take_measured();
        self.lay_wanted();
    }

    fn lay_wanted(&mut self)
    {
        let found = self.wanted.as_deref().and_then(|wanted| {
            return self.games.iter().enumerate().find_map(|(number, game)| {
                let Measured::Known(land) = &game.land else
                {
                    return None;
                };
                let place = land.places.iter().position(|place| return place.name == wanted);
                return (game.name == wanted || place.is_some()).then_some(Laid { game: number, place });
            });
        });
        if found.is_some()
        {
            (self.laid, self.wanted) = (found, None);
        }
    }

    fn take_measured(&mut self)
    {
        loop
        {
            let Some(answer) = self.coming.as_ref().map(Receiver::try_recv) else
            {
                return;
            };
            match answer
            {
                Ok((root, land)) =>
                {
                    let land = land.map_or(Measured::Unknown, |land| return Measured::Known(Arc::new(land)));
                    if let Some(game) = self.games.iter_mut().find(|game| return game.root == root)
                    {
                        game.land = land.clone();
                    }
                    self.kept.insert(root, land);
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) =>
                {
                    self.coming = None;
                    // One whose map could not even be tried is not waited for any longer.
                    for game in self.games.iter_mut().filter(|game| return matches!(game.land, Measured::NotYet))
                    {
                        game.land = Measured::Unknown;
                    }
                    return;
                }
            }
        }
    }

    pub(crate) fn is_measuring(&self) -> bool
    {
        return self.coming.is_some();
    }

    /// Whether this place is among those picked to compare.
    pub(crate) fn is_picked(&self, source: Option<usize>, name: &str) -> bool
    {
        return self.picked.iter().any(|pick| return pick.source == source && pick.name == name);
    }

    /// Pick a place to compare, or let go of it when it is picked already.
    pub(crate) fn pick(&mut self, pick: SidePick)
    {
        if self.is_picked(pick.source, &pick.name)
        {
            self.picked.retain(|other| return !(other.source == pick.source && other.name == pick.name));
        }
        else
        {
            self.picked.push(pick);
        }
    }

    /// Lay this land over the map, or take it away again when it lies there.
    pub(crate) fn turn(&mut self, laid: Laid)
    {
        self.laid = Some(laid).filter(|_| return self.laid != Some(laid));
    }

    /// The land that lies over the map, with the name of its game.
    pub(crate) fn laid_land(&self) -> Option<(&str, Arc<WorldLand>, Option<usize>)>
    {
        let Laid { game, place } = self.laid?;
        let game = self.games.get(game)?;
        let Measured::Known(land) = &game.land else
        {
            return None;
        };
        return Some((&game.name, Arc::clone(land), place.filter(|place| return *place < land.places.len())));
    }

    /// Its stencil in these colours: the ground, and the edge of it.
    pub(crate) fn laid_texture(&mut self, context: &egui::Context, colors: [Color32; 2]) -> Option<(TextureHandle, [f64; 2])>
    {
        let laid = self.laid?;
        let (_, land, place) = self.laid_land()?;
        let shape = &land.of(place).shape;
        if self.texture.as_ref().is_none_or(|(of, _)| return *of != laid)
        {
            self.texture = Some((laid, context.load_texture("laid_land", shape.picture(colors), TextureOptions::LINEAR)));
        }
        return self.texture.as_ref().map(|(_, texture)| return (texture.clone(), shape.metres));
    }
}

impl WorldLand
{
    fn of_map(map: &ShownMap) -> Option<Self>
    {
        let area = map.measure_land()?;
        let square_kilometres = area.whole?;
        let (whole, places) = area.shapes(map.sides_in_metres()?)?;
        let share = |name: &str| return area.compared.iter().find(|place| return place.name == name).map_or(0.0, |place| return place.share);
        let places: Vec<SizedLand> = places.into_iter().map(|(name, shape)| return SizedLand { size: square_kilometres * share(&name), name, shape }).collect();
        let districts = map
            .district_names()
            .into_iter()
            .filter_map(|name| {
                let shape = area.shape_of(map, &name)?;
                let size = area.size_of(map, &name).unwrap_or(0.0);
                return Some(SizedLand { name, size, shape });
            })
            .collect();
        return Some(Self { whole: SizedLand { name: String::new(), size: square_kilometres, shape: whole }, places, districts });
    }

    /// All of it, or one of its places.
    pub(crate) fn of(&self, place: Option<usize>) -> &SizedLand
    {
        return place.and_then(|place| return self.places.get(place)).unwrap_or(&self.whole);
    }
}

impl LandShape
{
    /// The size of the land in it, in square kilometres.
    #[cfg(test)]
    fn size(&self) -> f64
    {
        let [wide, high] = self.metres;
        // cast: allow a stencil has at most a few million cells
        let share = self.is_land.iter().filter(|is_land| return **is_land).count() as f64 / self.is_land.len().max(1) as f64;
        return wide * high * share * SQUARE_METRE;
    }

    /// A picture of it with a line along its edge.
    fn picture(&self, [ground, edge]: [Color32; 2]) -> ColorImage
    {
        let [width, height] = self.cells;
        let is_land = |column: Option<usize>, row: Option<usize>| {
            let (Some(column), Some(row)) = (column.filter(|column| return *column < width), row) else
            {
                return false;
            };
            return row.checked_mul(width).and_then(|start| return self.is_land.get(start.checked_add(column)?)).copied().unwrap_or(false);
        };
        let mut pixels = Vec::with_capacity(self.is_land.len());
        for row in 0..height
        {
            for column in 0..width
            {
                let around = [(column.checked_sub(1), Some(row)), (column.checked_add(1), Some(row)), (Some(column), row.checked_sub(1)), (Some(column), row.checked_add(1))];
                let color = match is_land(Some(column), Some(row))
                {
                    false => Color32::TRANSPARENT,
                    true if around.iter().all(|(column, row)| return is_land(*column, *row)) => ground,
                    true => edge,
                };
                pixels.push(color);
            }
        }
        return ColorImage { size: self.cells, pixels };
    }
}

/// Read the maps of these games one after the other. Nobody has to wait for the last one to
/// see the first, and when nobody listens any more the rest is left.
fn measure(context: &egui::Context, roots: Vec<PathBuf>) -> Receiver<Answer>
{
    let (sender, receiver) = channel();
    let context = context.clone();
    std::thread::spawn(move || {
        for root in roots
        {
            let request = SaveSource::default().newest(&root);
            // error: allow a game whose map cannot be read has no size, and the list says so
            let land = ShownMap::read(&request, &ManualMarks::default(), None).ok().and_then(|map| return WorldLand::of_map(&map.once_sharp()));
            if sender.send((root, land)).is_err()
            {
                return;
            }
            context.request_repaint();
        }
    });
    return receiver;
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    fn shape(is_land: &[bool], cells: [usize; 2]) -> LandShape
    {
        return LandShape { cells, is_land: is_land.to_vec(), metres: [1000.0, 2000.0] };
    }

    fn world(size: f64) -> WorldLand
    {
        let land = |name: &str, size: f64| return SizedLand { name: name.to_string(), size, shape: shape(&[true; 9], [3, 3]) };
        return WorldLand { whole: land("", size), places: vec![land("Town", size / 2.0)], districts: Vec::new() };
    }

    /// Lands whose maps come through the returned sender.
    fn lands(games: &[&str]) -> (OtherLands, std::sync::mpsc::Sender<Answer>)
    {
        let (sender, receiver) = channel();
        let games = games.iter().map(|name| return OtherGame { name: (*name).to_string(), root: PathBuf::from(name), land: Measured::NotYet }).collect();
        return (OtherLands { beside: PathBuf::from("open"), games, coming: Some(receiver), ..OtherLands::default() }, sender);
    }

    fn known(names: &[&str]) -> Vec<(String, PathBuf)>
    {
        return names.iter().map(|name| return ((*name).to_string(), PathBuf::from(name))).collect();
    }

    #[test]
    fn each_game_is_there_as_soon_as_it_is_measured_and_is_kept()
    {
        let context = egui::Context::default();
        let (mut lands, sender) = lands(&["one", "two"]);
        let games = known(&["one", "open", "two"]);
        sender.send((PathBuf::from("two"), Some(world(8.0)))).expect("somebody listens");
        lands.follow(&context, &games, Path::new("open"));
        assert!(matches!(lands.games.as_slice(), [OtherGame { land: Measured::NotYet, .. }, OtherGame { land: Measured::Known(land), .. }] if land.whole.size > 7.9));
        assert!(lands.is_measuring());
        sender.send((PathBuf::from("one"), None)).expect("somebody listens");
        drop(sender);
        lands.follow(&context, &games, Path::new("open"));
        assert!(matches!(lands.games.first().map(|game| return &game.land), Some(Measured::Unknown)) && !lands.is_measuring());

        lands.turn(Laid { game: 1, place: None });
        lands.follow(&context, &known(&["one", "two"]), Path::new("one"));
        assert!(lands.laid.is_none() && !lands.is_measuring(), "another map is open, and what is known is not read again");
        assert!(matches!(lands.games.as_slice(), [OtherGame { land: Measured::Known(_), .. }]));
    }

    #[test]
    fn no_map_is_read_before_somebody_opens_the_list()
    {
        let context = egui::Context::default();
        let games = known(&["a folder that is not there", "open"]);
        let mut lands = OtherLands::default();
        lands.follow(&context, &games, Path::new("open"));
        assert!(lands.games.len() == 1 && !lands.is_measuring());
        lands.is_open = true;
        lands.follow(&context, &games, Path::new("open"));
        assert!(lands.is_measuring() || matches!(lands.games[0].land, Measured::Unknown));
    }

    #[test]
    fn a_reader_that_ends_early_leaves_nobody_waiting()
    {
        let (mut lands, sender) = lands(&["one"]);
        drop(sender);
        lands.take_measured();
        assert!(matches!(lands.games.first().map(|game| return &game.land), Some(Measured::Unknown)));
    }

    #[test]
    fn land_is_laid_over_the_map_and_taken_away_with_the_same_click()
    {
        let context = egui::Context::default();
        let (mut lands, _sender) = lands(&["one"]);
        let town = Laid { game: 0, place: Some(0) };
        lands.turn(town);
        assert!(lands.laid_land().is_none(), "it is not known yet");
        lands.games[0].land = Measured::Known(Arc::new(world(8.0)));
        let (name, land, place) = lands.laid_land().expect("it is known");
        assert_eq!((name, land.of(place).name.as_str(), land.of(place).size), ("one", "Town", 4.0));
        assert_eq!(lands.laid_texture(&context, [Color32::RED, Color32::WHITE]).map(|(_, metres)| return metres), Some([1000.0, 2000.0]));
        lands.turn(town);
        assert!(lands.laid.is_none());
    }

    #[test]
    fn a_stencil_has_a_line_along_its_edge()
    {
        let mut is_land = [true; 25];
        is_land[24] = false;
        let shape = shape(&is_land, [5, 5]);
        assert!((shape.size() - 2.0 * 24.0 / 25.0).abs() < 1e-9);
        let picture = shape.picture([Color32::RED, Color32::WHITE]);
        let at = |column: usize, row: usize| return picture.pixels[row * 5 + column];
        assert_eq!([at(0, 0), at(2, 2), at(4, 4), at(4, 3), at(3, 3)], [Color32::WHITE, Color32::RED, Color32::TRANSPARENT, Color32::WHITE, Color32::RED]);
    }
}
