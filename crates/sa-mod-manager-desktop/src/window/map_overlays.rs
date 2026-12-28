//! What a save says about the ground, as it lies on the picture: who holds which
//! part of the city, and which squares the player has not been to.

use eframe::egui::{Color32, Pos2};
use super::area_part::AreaPart;
use super::coast::parts_ashore;
use super::map_panel::ShownMap;
use super::turf_border::{GroundBorder, borders_of};
use crate::capabilities::world_map::{Explored, ExploredSquares, Gang, Territories};
use crate::theme;

/// The grey that a gang's colour goes towards while its ground cannot be fought
/// for, and how far it goes. Each gang can still be told from the others.
const QUIET: Color32 = Color32::from_rgb(128, 130, 136);
const QUIETED: f32 = 0.6;

/// How strong a gang's colour may be. The games paint small marks with theirs; over
/// half a city the same green would be all one sees.
const STRONGEST: f32 = 0.155;

/// One gang territory on the picture.
pub(crate) struct TurfShape
{
    /// The checklist item it is.
    pub(crate) item: String,
    /// The colour of the gang that has it; nothing when nobody has.
    pub(crate) color: Option<Color32>,
    pub(crate) is_yours: bool,
    /// At this point of the story it can be neither won nor lost.
    pub(crate) is_muted: bool,
    pub(crate) parts: Vec<AreaPart>,
    /// Where the ground of its gang ends.
    pub(crate) borders: Vec<GroundBorder>,
}

/// What the player has not been to, whose places are 0 to 1 on both axes of the
/// picture.
#[derive(Default)]
pub(crate) struct UnseenGround
{
    /// The parts of the city, where the save has a mark for each.
    pub(crate) parts: Vec<AreaPart>,
    /// The corners of the squares, one after the other around each. Those below
    /// one another are one piece.
    pub(crate) squares: Vec<[Pos2; 4]>,
    /// The lines between what was seen and what was not.
    pub(crate) borders: Vec<[Pos2; 2]>,
}

impl TurfShape
{
    /// Where its marker goes when this place is outside of its ground: into the middle of
    /// its largest part. A game gives the middle of a box, which may lie in the sea.
    pub(super) fn ground_near(&self, place: Pos2) -> Option<Pos2>
    {
        if self.parts.iter().any(|part| return part.holds_place(place))
        {
            return None;
        }
        let largest = self.parts.iter().max_by(|one, other| return one.bounds.area().total_cmp(&other.bounds.area()))?;
        return largest.name_places.first().copied();
    }
}

/// The territories, the player's own last: their borders lie over the others.
pub(super) fn turf_shapes(map: &ShownMap) -> Vec<TurfShape>
{
    let Some(territories) = &map.model.territories else
    {
        return Vec::new();
    };
    let coast = map.picture.as_ref().and_then(|picture| return picture.coast());
    let mut shapes: Vec<TurfShape> = territories
        .held
        .iter()
        .map(|territory| {
            let outlines = territory.outlines.iter();
            let corners = outlines.map(|outline| return outline.iter().filter_map(|world| return map.place_of(*world)).collect::<Vec<Pos2>>()).collect();
            let holder = territories.holder_of(territory);
            return TurfShape {
                item: territory.item.clone(),
                color: holder.map(|gang| return turf_color(territories, gang)),
                is_yours: holder.is_some_and(|gang| return gang.is_yours),
                is_muted: territories.not_counted.is_some(),
                parts: parts_ashore(coast, corners),
                borders: Vec::new(),
            };
        })
        .filter(|shape| return !shape.parts.is_empty())
        .collect();
    let borders: Vec<Vec<GroundBorder>> = shapes.iter().map(|shape| return borders_among(shape, &shapes)).collect();
    for (shape, borders) in shapes.iter_mut().zip(borders)
    {
        shape.borders = borders;
    }
    shapes.sort_by_key(|shape| return shape.is_yours);
    return shapes;
}

/// The borders of a territory towards the ground of others.
fn borders_among(shape: &TurfShape, all: &[TurfShape]) -> Vec<GroundBorder>
{
    if shape.color.is_none()
    {
        return Vec::new();
    }
    let of_the_gang = all.iter().filter(|other| return other.color == shape.color).flat_map(|other| return &other.parts);
    let of_the_gang: Vec<&AreaPart> = of_the_gang.collect();
    let borders = shape.parts.iter().flat_map(|part| {
        let others: Vec<&AreaPart> = of_the_gang.iter().copied().filter(|other| return !std::ptr::eq(*other, part)).collect();
        return borders_of(part, &others);
    });
    return borders.collect();
}

/// The colour that stands for a gang on the map and in its legends: its own, no
/// stronger than suits a map, or a quiet shade of it while no territory can change
/// hands.
pub(crate) fn turf_color(territories: &Territories, gang: &Gang) -> Color32
{
    let [red, green, blue] = gang.color;
    let own = theme::calmed(Color32::from_rgb(red, green, blue), STRONGEST);
    return if territories.not_counted.is_some() { theme::mixed(own, QUIET, QUIETED) } else { own };
}

pub(super) fn unseen_ground(map: &ShownMap) -> UnseenGround
{
    return match &map.model.explored
    {
        Some(Explored::Squares(grid)) => unseen_squares(map, grid),
        Some(Explored::Parts(explored)) =>
        {
            let outlines = explored.parts.iter().filter(|part| return !part.is_seen).flat_map(|part| return &part.outlines);
            let corners = outlines.map(|outline| return outline.iter().filter_map(|world| return map.place_of(*world)).collect::<Vec<Pos2>>());
            UnseenGround { parts: corners.filter_map(AreaPart::new).collect(), ..UnseenGround::default() }
        }
        None => UnseenGround::default(),
    };
}

fn unseen_squares(map: &ShownMap, grid: &ExploredSquares) -> UnseenGround
{
    let mut ground = UnseenGround::default();
    let corner = |column: usize, row: usize| return map.place_of(grid.corner(column, row));
    for column in 0..grid.columns
    {
        let mut has_piece_above = false;
        for row in 0..grid.rows
        {
            if grid.is_seen(column, row) != Some(false)
            {
                has_piece_above = false;
                continue;
            }
            let (right, down) = (column.saturating_add(1), row.saturating_add(1));
            let around = [corner(column, row), corner(right, row), corner(right, down), corner(column, down)];
            let [Some(north_west), Some(north_east), Some(south_east), Some(south_west)] = around else
            {
                continue;
            };
            match ground.squares.last_mut().filter(|_| return has_piece_above)
            {
                Some([_, _, end_east, end_west]) => (*end_east, *end_west) = (south_east, south_west),
                None => ground.squares.push([north_west, north_east, south_east, south_west]),
            }
            has_piece_above = true;
            let beside = |column: Option<usize>, row: Option<usize>| return column.zip(row).and_then(|(column, row)| return grid.is_seen(column, row));
            let sides = [
                (beside(Some(column), row.checked_sub(1)), [north_west, north_east]),
                (beside(Some(right), Some(row)), [north_east, south_east]),
                (beside(Some(column), Some(down)), [south_east, south_west]),
                (beside(column.checked_sub(1), Some(row)), [south_west, north_west]),
            ];
            ground.borders.extend(sides.into_iter().filter(|(is_seen, _)| return *is_seen == Some(true)).map(|(_, side)| return side));
        }
    }
    return ground;
}
