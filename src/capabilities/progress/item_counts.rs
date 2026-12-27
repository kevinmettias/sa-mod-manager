//! The totals a save keeps of its done items, after an edit of the items.

use crate::capabilities::save_layout::annotated::AnnotatedLayout;
use crate::prelude::*;
use super::save_fields::SaveFields;
use super::schema::{ProgressCategory, ProgressLayout};
use super::state::{ItemState, StateSpec};

/// How far an edit of a save moves the totals that the save keeps itself, by
/// the field of each: a category's own count (`verify_count`), and the points of
/// the game's percentage that its done items are. The game adds one to a total
/// when an item is done, so a save with only the item changed contradicts
/// itself. A total can count more than the records show, so it is moved and not
/// set.
pub(crate) fn count_changes(
    progress: &ProgressLayout,
    before: &AnnotatedLayout,
    after: &AnnotatedLayout,
) -> BTreeMap<String, i64>
{
    let points = progress.game_percent_field.as_ref().filter(|_| return progress.game_percent_extract.is_none());
    let mut changes: BTreeMap<String, i64> = BTreeMap::new();
    for category in progress.categories.iter().filter(|category| return category.companion.is_none())
    {
        let verified = match &category.state
        {
            StateSpec::PerItem { verify_count, .. } => verify_count.as_ref(),
            StateSpec::Count { .. } => None,
        };
        let counted = points.filter(|_| return category.counts_toward_game_percent);
        if verified.is_none() && counted.is_none()
        {
            continue;
        }
        let change = done_items(category, after).saturating_sub(done_items(category, before));
        for field in [verified, counted].into_iter().flatten()
        {
            let total = changes.entry(field.clone()).or_default();
            *total = total.saturating_add(change);
        }
    }
    changes.retain(|_, change| return *change != 0);
    return changes;
}

fn done_items(category: &ProgressCategory, annotated: &AnnotatedLayout) -> i64
{
    let states = match &category.state
    {
        StateSpec::PerItem { states, .. } => states,
        StateSpec::Count { field, .. } =>
        {
            let total = i64::try_from(category.items.len()).unwrap_or(i64::MAX);
            let count = annotated.fields.iter().find(|stored| return stored.path == *field);
            return count.and_then(|count| return count.value.as_i64()).unwrap_or(0).min(total);
        }
    };
    let searched = states.iter().filter_map(ItemState::searched_array).collect();
    let fields = SaveFields::new(annotated, &searched);
    let done = states.iter().filter(|state| return state.evaluate(&fields) == Some(true)).count();
    return i64::try_from(done).unwrap_or(i64::MAX);
}
