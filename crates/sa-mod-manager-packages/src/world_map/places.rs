//! Where the items of a checklist category are: positions joined to items, and
//! the name of a place that several items share.

use crate::prelude::*;
use super::MarkerPosition;

/// Where one item is.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ItemPlace
{
    pub(super) world: [f64; 2],
    /// Further places where it can be begun just as well, and where it ends then.
    pub(super) others: Vec<([f64; 2], Option<[f64; 2]>)>,
    /// Where it ends, such as the landing of a jump.
    pub(super) end: Option<[f64; 2]>,
}

impl ItemPlace
{
    fn at(position: &MarkerPosition) -> Self
    {
        return Self { world: position.world, others: Vec::new(), end: position.end };
    }
}

/// The place of every item of one category, in checklist order.
pub(super) struct ItemPlaces
{
    pub(super) places: Vec<Option<ItemPlace>>,
    /// Why items have no position, when some have none.
    pub(super) gap: Option<String>,
}

impl ItemPlaces
{
    pub(super) fn unknown(reason: String) -> Self
    {
        return Self {
            places: Vec::new(),
            gap: Some(reason),
        };
    }
}

/// How many items a note names.
const NAMED_GAPS: usize = 3;

/// Join positions to checklist items: by id when the positions name the items,
/// otherwise by order. Order says nothing when the counts differ, so then no
/// item is placed. In a shared layer a position also stands for every item
/// whose id is its own, a dash and a number: the levels of one activity. An id
/// that comes again has further places for the same item, unless they have numbers:
/// then the item is at one of them only. `names` are those of the items, for what is
/// told about them.
pub(super) fn place_items(ids: &[&str], names: &[&str], positions: &[MarkerPosition], is_shared: bool) -> ItemPlaces
{
    let mut by_id: BTreeMap<&str, ItemPlace> = BTreeMap::new();
    for position in positions
    {
        if let Some(id) = position.id.as_deref()
        {
            by_id
                .entry(id)
                .and_modify(|place| place.others.extend(position.number.is_none().then_some((position.world, position.end))))
                .or_insert_with(|| return ItemPlace::at(position));
        }
    }
    if positions.iter().any(|position| return position.id.is_none())
    {
        if positions.len() != ids.len()
        {
            return ItemPlaces::unknown(format!(
                "there are {} positions for {} checklist items, so none can be matched",
                positions.len(),
                ids.len()
            ));
        }
        return ItemPlaces {
            places: positions.iter().map(|position| return Some(ItemPlace::at(position))).collect(),
            gap: None,
        };
    }
    let places: Vec<Option<ItemPlace>> = ids.iter().map(|id| return found_by_id(&by_id, id, is_shared).cloned()).collect();
    let without: Vec<&str> =
        names.iter().zip(&places).filter(|(_, place)| return place.is_none()).map(|(name, _)| return *name).collect();
    if without.is_empty()
    {
        return ItemPlaces { places, gap: None };
    }
    return ItemPlaces {
        places,
        gap: Some(format!(
            "there is no position for {} of {} items ({})",
            without.len(),
            ids.len(),
            first_names(&without)
        )),
    };
}

/// What belongs to an item by its own id, or in a shared layer by the id it shares.
pub(super) fn found_by_id<'f, T>(by_id: &'f BTreeMap<&str, T>, id: &str, is_shared: bool) -> Option<&'f T>
{
    let shared = shared_id(id).filter(|_| return is_shared);
    return by_id.get(id).or_else(|| return by_id.get(shared?));
}

/// The id of the place an item shares with others: `chop01` for `chop01-3`.
fn shared_id(id: &str) -> Option<&str>
{
    let (place, number) = id.rsplit_once('-')?;
    let is_numbered = !number.is_empty() && number.bytes().all(|byte| return byte.is_ascii_digit());
    return is_numbered.then_some(place);
}

pub(super) fn first_names(names: &[&str]) -> String
{
    let mut named: Vec<&str> = names.iter().copied().take(NAMED_GAPS).collect();
    if names.len() > NAMED_GAPS
    {
        named.push("...");
    }
    return named.join(", ");
}
