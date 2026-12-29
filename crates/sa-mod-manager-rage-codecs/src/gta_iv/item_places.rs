//! The places of a checklist's items, as a position codec answers them.

use std::borrow::Cow;

use crate::CodecError;

use super::script_places::Point;

/// Places in the order of the checklist, or each with the id of its item.
#[derive(Clone, Debug, PartialEq)]
pub enum ItemPlaces
{
    Listed(Vec<Point>),
    /// Listed the same way, each with how high it is, where the script says so.
    Raised(Vec<(Point, Option<f64>)>),
    /// Listed the same way, each with where it ends.
    Spans(Vec<Span>),
    /// An id that comes again has further places for the same item.
    Named(Vec<(String, Point)>),
    Chosen(Vec<Choice>),
    /// Places of several kinds that are no items of a checklist.
    Told(Vec<Told>),
}

/// A place with what is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Told
{
    pub kind: &'static str,
    pub place: Point,
    pub height: Option<f64>,
    pub name: Cow<'static, str>,
    pub note: Option<String>,
}

/// Where an item begins and where it ends, such as a jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span
{
    pub start: Point,
    pub end: Point,
}

/// One of several places for an item. The save has the number of the one that
/// counts, such as which meeting is next. The one without a number stands for the
/// item while the save has none.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice
{
    pub id: String,
    pub number: Option<i32>,
    pub place: Point,
    /// Where it ends.
    pub end: Option<Point>,
}

/// The places the save chooses from, or why there is none.
pub(super) fn chosen(
    category: &str,
    choices: impl IntoIterator<Item = Choice>,
) -> Result<ItemPlaces, CodecError>
{
    let choices: Vec<Choice> = choices.into_iter().collect();
    return if choices.is_empty() { Err(no_place(category)) } else { Ok(ItemPlaces::Chosen(choices)) };
}

fn no_place(category: &str) -> CodecError
{
    return CodecError::new(format!("the game's files name no place for {category}"));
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
        return Err(no_place(category));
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
