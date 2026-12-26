//! The totals a save keeps of its done items, after an edit of the items.

use crate::capabilities::save_layout::annotated::AnnotatedLayout;
use crate::prelude::*;
use super::save_fields::SaveFields;
use super::schema::ProgressLayout;
use super::state::{ItemState, StateSpec};

/// How far an edit of a save moves the totals that the save keeps itself, by
/// the field of each (`verify_count`). The game adds one to a total when an
/// item is done, so a save with only the item changed contradicts itself. A
/// total can count more than the records show, so it is moved and not set.
pub(crate) fn count_changes(
    progress: &ProgressLayout,
    before: &AnnotatedLayout,
    after: &AnnotatedLayout,
) -> BTreeMap<String, i64>
{
    let mut changes = BTreeMap::new();
    for category in progress.categories.iter().filter(|category| return category.companion.is_none())
    {
        let StateSpec::PerItem { states, verify_count: Some(field) } = &category.state else
        {
            continue;
        };
        let change = done_items(states, after).saturating_sub(done_items(states, before));
        if change != 0
        {
            changes.insert(field.clone(), change);
        }
    }
    return changes;
}

fn done_items(states: &[ItemState], annotated: &AnnotatedLayout) -> i64
{
    let searched = states.iter().filter_map(ItemState::searched_array).collect();
    let fields = SaveFields::new(annotated, &searched);
    let done = states.iter().filter(|state| return state.evaluate(&fields) == Some(true)).count();
    return i64::try_from(done).unwrap_or(i64::MAX);
}
