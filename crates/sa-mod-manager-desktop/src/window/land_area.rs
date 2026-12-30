//! How large the land of a map is: all of it, each place that has a name, and any of them
//! together. It is counted on the picture, cell by cell, so water within the outline of a
//! city is not land, and ground that two places share counts once.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use eframe::egui::{ColorImage, Pos2};

use super::coast::dry_cells;
use super::egui::Color32;
use super::map_panel::ShownMap;
use super::outlined_area::OutlinedArea;

/// A square metre as a part of a square kilometre.
const SQUARE_METRE: f64 = 1e-6;

/// Which cells of a picture are land.
pub(super) struct LandGrid
{
    width: usize,
    height: usize,
    is_dry: Vec<bool>,
}

/// A place and how much land it has.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlaceSize
{
    pub(crate) name: String,
    /// Its land as a share of all land.
    pub(crate) share: f64,
    /// Its ground in pieces of four corners that do not overlap, 0 to 1 on both axes of
    /// the picture.
    pieces: Vec<[Pos2; 4]>,
}

/// Land as a stencil: which cells of a picture are land, and how large it is in the world.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LandShape
{
    /// How many cells it is wide and high.
    pub(crate) cells: [usize; 2],
    pub(crate) is_land: Vec<bool>,
    /// The same in metres.
    pub(crate) metres: [f64; 2],
}

/// The land of one map.
pub(crate) struct LandArea
{
    grid: LandGrid,
    /// So many cells are land.
    dry: usize,
    /// All land in square kilometres, for a game that measures in metres.
    pub(crate) whole: Option<f64>,
    /// The colours of the picture do not tell what is water, so all of it counts.
    pub(crate) has_water_in_it: bool,
    /// What can be compared, the largest first: the cities and counties of a map that has
    /// some, and its districts otherwise.
    pub(crate) compared: Vec<PlaceSize>,
    /// The share of the land that belongs to none of what is compared.
    pub(crate) elsewhere: f64,
}

/// The land of a map once somebody asked for it. It is measured beside the window.
#[derive(Default)]
pub(crate) struct LandSearch
{
    is_begun: AtomicBool,
    found: OnceLock<Option<LandArea>>,
}

impl LandGrid
{
    /// `sea` is the colour of the water, if the picture has one.
    pub(super) fn of(picture: &ColorImage, sea: Option<Color32>) -> Self
    {
        let [width, height] = picture.size;
        let is_dry = sea.map_or_else(|| return vec![true; picture.pixels.len()], |sea| return dry_cells(picture, sea));
        return Self { width, height, is_dry };
    }

    /// Give the cells of each row whose middle lies in a piece without a dent.
    fn rows_of(&self, piece: &[Pos2; 4], mut take: impl FnMut(std::ops::Range<usize>))
    {
        // cast: allow a side has at most a few thousand cells
        let (wide, high) = (self.width as f32, self.height as f32);
        let corners = piece.map(|corner| return [corner.x * wide, corner.y * high]);
        let [top, bottom] = corners.iter().fold([f32::MAX, f32::MIN], |[top, bottom], [_, y]| return [top.min(*y), bottom.max(*y)]);
        // The first cell whose middle lies at or after a place.
        // cast: allow a place before the picture is its beginning
        let cell_at = |place: f32, side: usize| return ((place - 0.5).ceil().max(0.0) as usize).min(side);
        for row in cell_at(top, self.height)..cell_at(bottom, self.height)
        {
            // cast: allow a side has at most a few thousand cells
            let middle = row as f32 + 0.5;
            let mut reach = [f32::MAX, f32::MIN];
            for ([from_x, from_y], [to_x, to_y]) in corners.iter().zip(corners.iter().cycle().skip(1))
            {
                if (*from_y <= middle) != (*to_y <= middle)
                {
                    let x = from_x + (middle - from_y) * (to_x - from_x) / (to_y - from_y);
                    reach = [reach[0].min(x), reach[1].max(x)];
                }
            }
            let start = row.saturating_mul(self.width);
            take(start.saturating_add(cell_at(reach[0], self.width))..start.saturating_add(cell_at(reach[1], self.width)));
        }
    }

    /// How many cells of pieces that do not overlap are land.
    fn land_in(&self, pieces: &[[Pos2; 4]]) -> usize
    {
        let mut count: usize = 0;
        for piece in pieces
        {
            self.rows_of(piece, |cells| {
                let dry = self.is_dry.get(cells).into_iter().flatten().filter(|dry| return **dry).count();
                count = count.saturating_add(dry);
            });
        }
        return count;
    }

    /// The same for pieces that can overlap: what several hold counts once.
    fn land_in_any<'p>(&self, pieces: impl Iterator<Item = &'p [Pos2; 4]>) -> usize
    {
        return self.land_cells(pieces).iter().filter(|is_land| return **is_land).count();
    }

    /// Which cells are land within pieces that can overlap.
    fn land_cells<'p>(&self, pieces: impl Iterator<Item = &'p [Pos2; 4]>) -> Vec<bool>
    {
        let mut marked = vec![false; self.is_dry.len()];
        for piece in pieces
        {
            self.rows_of(piece, |cells| {
                if let Some(cells) = marked.get_mut(cells)
                {
                    cells.fill(true);
                }
            });
        }
        for (marked, dry) in marked.iter_mut().zip(&self.is_dry)
        {
            *marked &= *dry;
        }
        return marked;
    }

    /// These cells as a stencil, no larger than the land in it. `sides` are those of the
    /// picture in metres.
    fn stencil(&self, is_land: &[bool], sides: [f64; 2]) -> Option<LandShape>
    {
        let rows = || return is_land.chunks(self.width.max(1));
        let is_in = |row: &&[bool]| return row.contains(&true);
        let top = rows().position(|row| return is_in(&row))?;
        let bottom = self.height.saturating_sub(rows().rev().position(|row| return is_in(&row))?);
        let left = rows().filter_map(|row| return row.iter().position(|is_land| return *is_land)).min()?;
        let right = rows().filter_map(|row| return row.iter().rposition(|is_land| return *is_land)).max()?.saturating_add(1);
        let cells = [right.saturating_sub(left), bottom.saturating_sub(top)];
        let cut = rows().skip(top).take(cells[1]).flat_map(|row| return row.get(left..right).unwrap_or_default()).copied().collect();
        let metres = [sides[0] * part(cells[0], self.width), sides[1] * part(cells[1], self.height)];
        return Some(LandShape { cells, is_land: cut, metres });
    }
}

impl LandArea
{
    /// `places` are what is compared, each with its ground; `surface` is what the whole
    /// picture covers in square metres.
    fn measured(grid: LandGrid, has_water_in_it: bool, surface: Option<f64>, places: Vec<(String, Vec<[Pos2; 4]>)>) -> Option<Self>
    {
        let dry = grid.is_dry.iter().filter(|dry| return **dry).count();
        if dry == 0
        {
            return None;
        }
        let sized = places.into_iter().map(|(name, pieces)| {
            let share = part(grid.land_in(&pieces), dry);
            return PlaceSize { name, share, pieces };
        });
        let mut compared: Vec<PlaceSize> = sized.filter(|place| return place.share > 0.0).collect();
        compared.sort_by(|one, other| return other.share.total_cmp(&one.share).then_with(|| return one.name.cmp(&other.name)));
        let elsewhere = 1.0 - part(grid.land_in_any(compared.iter().flat_map(|place| return &place.pieces)), dry);
        let whole = surface.map(|surface| return surface * part(dry, grid.is_dry.len()) * SQUARE_METRE);
        return Some(Self { grid, dry, whole, has_water_in_it, compared, elsewhere });
    }

    /// All land as a stencil, and that of each place that is compared, by its name. `sides`
    /// are those of the picture in metres.
    pub(super) fn shapes(&self, sides: [f64; 2]) -> Option<(LandShape, Vec<(String, LandShape)>)>
    {
        let whole = self.grid.stencil(&self.grid.is_dry, sides)?;
        let places = self.compared.iter().filter_map(|place| return Some((place.name.clone(), self.grid.stencil(&self.grid.land_cells(place.pieces.iter()), sides)?)));
        return Some((whole, places.collect()));
    }

    /// The ground of a place of this map on its picture: of what is compared, or of any
    /// district that has ground there.
    fn ground_of_place(&self, map: &ShownMap, name: &str) -> Option<Vec<[Pos2; 4]>>
    {
        return match self.compared.iter().find(|place| return place.name == name)
        {
            Some(place) => Some(place.pieces.clone()),
            None => map.ground_on_picture(name),
        };
    }

    /// The land of a place of this map as a stencil, by its name, such as an island or a
    /// district of a city.
    pub(crate) fn shape_of(&self, map: &ShownMap, name: &str) -> Option<LandShape>
    {
        let sides = map.sides_in_metres()?;
        let pieces = self.ground_of_place(map, name)?;
        return self.grid.stencil(&self.grid.land_cells(pieces.iter()), sides);
    }

    /// How large the land of a place of this map is in square kilometres, where the map says.
    pub(crate) fn size_of(&self, map: &ShownMap, name: &str) -> Option<f64>
    {
        let whole = self.whole?;
        let pieces = self.ground_of_place(map, name)?;
        let dry = self.grid.is_dry.iter().filter(|dry| return **dry).count();
        return Some(whole * part(self.grid.land_in_any(pieces.iter()), dry));
    }

    /// The land of these places together as a share of all land.
    pub(crate) fn together(&self, picked: &[OutlinedArea]) -> f64
    {
        // The outline of a district is as good as its ground; of what is compared the sum
        // has to be exactly that of the list.
        let ground = |area: &'_ OutlinedArea| return self.compared.iter().find(|place| return place.name == area.name).map(|place| return &place.pieces);
        let pieces = picked.iter().flat_map(|area| return ground(area).unwrap_or(&area.pieces));
        return part(self.grid.land_in_any(pieces), self.dry);
    }
}

/// `count` as a share of `of`.
fn part(count: usize, of: usize) -> f64
{
    // cast: allow a grid has at most a few million cells
    return count as f64 / of.max(1) as f64;
}

impl ShownMap
{
    /// The land of this map: `None` while it is measured, and `Some(None)` when it cannot be.
    pub(crate) fn land_area(&self) -> Option<Option<&LandArea>>
    {
        return self.land_search.found.get().map(Option::as_ref);
    }

    /// Measure the land beside the window, once.
    pub(super) fn find_land_area(map: &Arc<Self>, context: &super::egui::Context)
    {
        if map.land_search.is_begun.swap(true, Ordering::Relaxed)
        {
            return;
        }
        let (map, context) = (Arc::clone(map), context.clone());
        std::thread::spawn(move || {
            // error: allow only the thread that began it says what it found
            let _ = map.land_search.found.set(map.measure_land());
            context.request_repaint();
        });
    }

    pub(super) fn measure_land(&self) -> Option<LandArea>
    {
        let (grid, has_water_in_it) = self.picture.as_ref()?.land_grid()?;
        let has_regions = self.districts.iter().filter(|district| return district.is_region).count() > 1;
        let compared = self.districts.iter().filter(|district| return district.is_region || !has_regions);
        let places = compared.filter_map(|district| return Some((district.name.clone(), self.ground_on_picture(&district.name)?)));
        return LandArea::measured(grid, has_water_in_it, self.surface(), places.collect());
    }

    /// The ground of a place as the game has it, water included, 0 to 1 on both axes.
    fn ground_on_picture(&self, name: &str) -> Option<Vec<[Pos2; 4]>>
    {
        let ground = self.model.ground_of(name)?;
        let piece = |piece: &[[f64; 2]; 4]| {
            let [one, two, three, four] = piece.map(|corner| return self.place_of(corner));
            return Some([one?, two?, three?, four?]);
        };
        return ground.pieces.iter().map(piece).collect();
    }

    /// The names of the districts of this map, as the game shows them.
    pub(crate) fn district_names(&self) -> Vec<String>
    {
        return self.districts.iter().map(|district| return district.name.clone()).collect();
    }

    /// How many metres of the world the picture is wide and high; none for a game of which
    /// nobody says what it measures in.
    pub(crate) fn sides_in_metres(&self) -> Option<[f64; 2]>
    {
        let [corner, right, below] = [Pos2::ZERO, Pos2::new(1.0, 0.0), Pos2::new(0.0, 1.0)].map(|point| return self.world_at(point));
        let ([x, y], [right_x, right_y], [below_x, below_y]) = (corner?, right?, below?);
        return self.model.layout.routes.is_in_metres.then(|| return [(right_x - x).hypot(right_y - y), (below_x - x).hypot(below_y - y)]);
    }

    /// How many square metres of the world the picture covers.
    fn surface(&self) -> Option<f64>
    {
        let is_in_metres = self.model.layout.routes.is_in_metres;
        let [corner, right, below] = [Pos2::ZERO, Pos2::new(1.0, 0.0), Pos2::new(0.0, 1.0)].map(|point| return self.world_at(point));
        let ([x, y], [right_x, right_y], [below_x, below_y]) = (corner?, right?, below?);
        // Also for a picture that is turned.
        return is_in_metres.then(|| return ((right_x - x) * (below_y - y) - (right_y - y) * (below_x - x)).abs());
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::pos2;

    const SEA: Color32 = Color32::from_rgb(20, 60, 110);
    const LAND: Color32 = Color32::from_rgb(90, 140, 60);

    /// An island of 60 by 80 cells in a sea of 100 by 100, ten cells from the left and top.
    fn island() -> ColorImage
    {
        let mut picture = ColorImage::new([100, 100], SEA);
        for (number, pixel) in picture.pixels.iter_mut().enumerate()
        {
            let (column, row) = (number % 100, number / 100);
            if (10..70).contains(&column) && (10..90).contains(&row)
            {
                *pixel = LAND;
            }
        }
        return picture;
    }

    fn square(left: f32, top: f32, right: f32, bottom: f32) -> Vec<[Pos2; 4]>
    {
        return vec![[pos2(left, top), pos2(right, top), pos2(right, bottom), pos2(left, bottom)]];
    }

    fn close(one: f64, other: f64) -> bool
    {
        return (one - other).abs() < 0.001;
    }

    /// The west has half of the island and much sea, and the east has a quarter of the
    /// island. All of the picture is ten by ten kilometres.
    fn measured() -> LandArea
    {
        let places = vec![
            ("East".to_string(), square(0.4, 0.5, 1.0, 1.0)),
            ("West".to_string(), square(0.0, 0.0, 0.4, 1.0)),
            ("At sea".to_string(), square(0.8, 0.0, 1.0, 0.4)),
        ];
        return LandArea::measured(LandGrid::of(&island(), Some(SEA)), false, Some(1e8), places).expect("there is land");
    }

    #[test]
    fn only_the_land_of_a_place_counts()
    {
        let land = measured();
        assert!(land.whole.is_some_and(|whole| return close(whole, 48.0)), "{:?}", land.whole);
        let compared: Vec<(&str, bool)> = land.compared.iter().map(|place| return (place.name.as_str(), close(place.share, if place.name == "West" { 0.5 } else { 0.25 }))).collect();
        assert_eq!(compared, [("West", true), ("East", true)], "the largest first, and nothing without land");
        assert!(close(land.elsewhere, 0.25));
    }

    #[test]
    fn ground_that_two_places_share_counts_once()
    {
        let land = measured();
        let picked = |name: &str, pieces: Vec<[Pos2; 4]>| return OutlinedArea { name: name.to_string(), is_region: false, lines: Vec::new(), pieces };
        let harbour = picked("Harbour", square(0.0, 0.0, 0.25, 0.5));
        // The outline ends at the coast; what is measured is the ground of the list.
        let [west, east] = [picked("West", square(0.1, 0.1, 0.2, 0.2)), picked("East", Vec::new())];
        assert!(close(land.together(std::slice::from_ref(&harbour)), 0.125));
        assert!(close(land.together(&[west.clone(), harbour]), 0.5), "the harbour lies in the west");
        assert!(close(land.together(&[west, east]), 0.75));
        assert!(close(land.together(&[]), 0.0));
    }

    #[test]
    fn where_no_colour_is_the_sea_all_of_it_counts()
    {
        let places = vec![("North".to_string(), square(0.0, 0.0, 1.0, 0.5)), ("South".to_string(), square(0.0, 0.5, 1.0, 1.0))];
        let land = LandArea::measured(LandGrid::of(&island(), None), true, None, places).expect("all of it counts");
        assert_eq!((land.compared.len(), land.whole), (2, None));
        assert!(land.compared.iter().all(|place| return close(place.share, 0.5)) && close(land.elsewhere, 0.0));
    }

    #[test]
    fn a_slanted_piece_has_half_of_the_square_around_it()
    {
        let grid = LandGrid::of(&ColorImage::new([200, 200], LAND), None);
        let corner = pos2(1.0, 1.0);
        let count = grid.land_in(&[[pos2(0.0, 0.0), pos2(1.0, 0.0), corner, corner]]);
        assert!((19_800..=20_200).contains(&count), "{count}");
    }
}
