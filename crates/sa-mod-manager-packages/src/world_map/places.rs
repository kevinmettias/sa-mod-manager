//! Where the items of a checklist category are: positions joined to items, and
//! the name of a place that several items share.

use crate::prelude::*;
use super::MarkerPosition;

/// The world position of every item of one category, in checklist order.
pub(super) struct ItemPlaces
{
    pub(super) worlds: Vec<Option<[f64; 2]>>,
    /// Why items have no position, when some have none.
    pub(super) gap: Option<String>,
}

impl ItemPlaces
{
    pub(super) fn unknown(reason: String) -> Self
    {
        return Self {
            worlds: Vec::new(),
            gap: Some(reason),
        };
    }
}

/// How many items a note names.
const NAMED_GAPS: usize = 3;

/// Join positions to checklist items: by id when the positions name the items,
/// otherwise by order. Order says nothing when the counts differ, so then no
/// item is placed. In a shared layer a position also stands for every item
/// whose id is its own, a dash and a number: the levels of one activity. `names`
/// are those of the items, for what is told about them.
pub(super) fn place_items(ids: &[&str], names: &[&str], positions: &[MarkerPosition], is_shared: bool) -> ItemPlaces
{
    let by_id: Option<BTreeMap<&str, [f64; 2]>> = positions
        .iter()
        .map(|position| Some((position.id.as_deref()?, position.world)))
        .collect();
    let Some(by_id) = by_id else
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
            worlds: positions.iter().map(|position| Some(position.world)).collect(),
            gap: None,
        };
    };
    let worlds: Vec<Option<[f64; 2]>> = ids
        .iter()
        .map(|id| {
            let shared = shared_id(id).filter(|_| return is_shared);
            return by_id.get(id).or_else(|| return by_id.get(shared?)).copied();
        })
        .collect();
    let without: Vec<&str> =
        names.iter().zip(&worlds).filter(|(_, world)| return world.is_none()).map(|(name, _)| return *name).collect();
    if without.is_empty()
    {
        return ItemPlaces { worlds, gap: None };
    }
    return ItemPlaces {
        worlds,
        gap: Some(format!(
            "there is no position for {} of {} items ({})",
            without.len(),
            ids.len(),
            first_names(&without)
        )),
    };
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
