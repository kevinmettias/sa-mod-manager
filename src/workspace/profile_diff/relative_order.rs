//! Rank and pairwise order comparison of the mods both profiles enable.

use super::{BTreeMap, ProfileModEntry, RelativeOrderChange};

/// Ids enabled in both profiles, ordered the way each profile's sorted
/// `(load_order, id)` put them. Used for rank and pair comparisons.
pub(super) fn common_enabled_ids(
    left: &BTreeMap<&str, &ProfileModEntry>,
    right: &BTreeMap<&str, &ProfileModEntry>,
) -> Vec<String>
{
    let mut ids: Vec<String> = left
        .iter()
        .filter(|(id, entry)| entry.enabled && right.get(*id).is_some_and(|other| other.enabled))
        .map(|(id, _)| id.to_string())
        .collect();
    ids.sort_by(|left_id, right_id| {
        let left_a = left.get(left_id.as_str()).expect("the id came from the left map");
        let left_b = left.get(right_id.as_str()).expect("the id came from the left map");
        left_a
            .load_order
            .cmp(&left_b.load_order)
            .then_with(|| left_a.id.cmp(&left_b.id))
    });
    return ids;
}

pub(super) fn rank_map(
    ids: &[String],
    by_id: &BTreeMap<&str, &ProfileModEntry>,
) -> BTreeMap<String, usize>
{
    let mut ordered: Vec<&str> = ids.iter().map(String::as_str).collect();
    ordered.sort_by(|first_id, second_id| {
        let left = by_id.get(first_id).expect("rank input comes from the same profile");
        let right = by_id.get(second_id).expect("rank input comes from the same profile");
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    return ordered
        .into_iter()
        .enumerate()
        .map(|(index, id)| (id.to_string(), index + 1))
        .collect();
}

pub(super) fn relative_order_changes(
    ids: &[String],
    left: &BTreeMap<&str, &ProfileModEntry>,
    right: &BTreeMap<&str, &ProfileModEntry>,
) -> Vec<RelativeOrderChange>
{
    let mut changes = Vec::new();
    for first_index in 0..ids.len()
    {
        for second_index in (first_index + 1)..ids.len()
        {
            let first = &ids[first_index];
            let second = &ids[second_index];
            let left_first = left.get(first.as_str()).expect("the id came from the left map");
            let left_second = left.get(second.as_str()).expect("the id came from the left map");
            let right_first = right.get(first.as_str()).expect("the id came from the right map");
            let right_second = right.get(second.as_str()).expect("the id came from the right map");
            let left_before = order_key(left_first) < order_key(left_second);
            let right_before = order_key(right_first) < order_key(right_second);
            if left_before != right_before
            {
                changes.push(RelativeOrderChange {
                    first: first.clone(),
                    second: second.clone(),
                    left_first_before_second: left_before,
                    right_first_before_second: right_before,
                });
            }
        }
    }
    return changes;
}

pub(super) fn order_key(entry: &ProfileModEntry) -> OrderKey<'_>
{
    return OrderKey {
        load_order: entry.load_order,
        id: entry.id.as_str(),
    };
}

/// The order a profile loads a mod in: its number, then its id as the tie.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct OrderKey<'a>
{
    pub(super) load_order: i32,
    pub(super) id: &'a str,
}
