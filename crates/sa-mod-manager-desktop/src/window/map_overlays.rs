//! What a save says about the ground, as it lies on the picture: who holds which
//! part of the city, and which squares the player has not been to.

use eframe::egui::{Color32, Pos2};
use super::area_part::AreaPart;
use super::map_panel::ShownMap;

/// One gang territory on the picture.
pub(crate) struct TurfShape
{
    /// The colour of the gang that has it; nothing when nobody has.
    pub(crate) color: Option<Color32>,
    pub(crate) is_yours: bool,
    pub(crate) parts: Vec<AreaPart>,
}

/// The squares the player has not been to, whose places are 0 to 1 on both axes
/// of the picture.
#[derive(Default)]
pub(crate) struct UnseenGround
{
    /// The corners of each square, one after the other around it.
    pub(crate) squares: Vec<[Pos2; 4]>,
    /// The lines between what was seen and what was not.
    pub(crate) borders: Vec<[Pos2; 2]>,
}

/// The territories, the player's own last: their borders lie over the others.
pub(super) fn turf_shapes(map: &ShownMap) -> Vec<TurfShape>
{
    let Some(territories) = &map.model.territories else
    {
        return Vec::new();
    };
    let mut shapes: Vec<TurfShape> = territories
        .held
        .iter()
        .map(|territory| {
            let outlines = territory.outlines.iter();
            let corners = outlines.map(|outline| return outline.iter().filter_map(|world| return map.place_of(*world)).collect::<Vec<Pos2>>());
            let holder = territories.holder_of(territory);
            return TurfShape {
                color: holder.map(|gang| return gang_color(gang.color)),
                is_yours: holder.is_some_and(|gang| return gang.is_yours),
                parts: corners.filter_map(AreaPart::new).collect(),
            };
        })
        .filter(|shape| return !shape.parts.is_empty())
        .collect();
    shapes.sort_by_key(|shape| return shape.is_yours);
    return shapes;
}

pub(crate) fn gang_color([red, green, blue]: [u8; 3]) -> Color32
{
    return Color32::from_rgb(red, green, blue);
}

pub(super) fn unseen_ground(map: &ShownMap) -> UnseenGround
{
    let mut ground = UnseenGround::default();
    let Some(grid) = &map.model.explored else
    {
        return ground;
    };
    let corner = |column: usize, row: usize| return map.place_of(grid.corner(column, row));
    for column in 0..grid.columns
    {
        for row in 0..grid.rows
        {
            if grid.is_seen(column, row) != Some(false)
            {
                continue;
            }
            let (right, down) = (column.saturating_add(1), row.saturating_add(1));
            let around = [corner(column, row), corner(right, row), corner(right, down), corner(column, down)];
            let [Some(north_west), Some(north_east), Some(south_east), Some(south_west)] = around else
            {
                continue;
            };
            ground.squares.push([north_west, north_east, south_east, south_west]);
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
