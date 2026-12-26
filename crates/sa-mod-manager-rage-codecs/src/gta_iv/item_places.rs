//! The places of a checklist's items, as a position codec answers them.

use crate::CodecError;

use super::script_places::Point;

/// Places in the order of the checklist, or each with the id of its item.
#[derive(Clone, Debug, PartialEq)]
pub enum ItemPlaces
{
    Listed(Vec<Point>),
    Named(Vec<(String, Point)>),
}

/// The items whose place was found, or why there is none.
pub(super) fn named(
    category: &str,
    items: impl IntoIterator<Item = (impl Into<String>, Option<Point>)>,
) -> Result<ItemPlaces, CodecError>
{
    let found: Vec<(String, Point)> = items
        .into_iter()
        .filter_map(|(id, point)| return Some((id.into(), point?)))
        .collect();
    if found.is_empty()
    {
        return Err(CodecError::new(format!("the scripts name no place for {category}")));
    }
    return Ok(ItemPlaces::Named(found));
}

/// The id of an item of a counted category, whose first is number 0:
/// `drug_deliveries-07`.
pub(super) fn numbered(category: &str, number: usize) -> String
{
    return format!("{category}-{number:02}");
}

/// One place for every item of a counted category.
pub(super) fn all_at(
    category: &str,
    count: usize,
    point: Option<Point>,
) -> Result<ItemPlaces, CodecError>
{
    return named(category, (0..count).map(|number| return (numbered(category, number), point)));
}

/// The items of a counted category at several places in turn.
pub(super) fn in_turn(
    category: &str,
    count: usize,
    points: &[Point],
) -> Result<ItemPlaces, CodecError>
{
    let items = (0..count).zip(points.iter().copied().map(Some).cycle());
    return named(category, items.map(|(number, point)| return (numbered(category, number), point)));
}
