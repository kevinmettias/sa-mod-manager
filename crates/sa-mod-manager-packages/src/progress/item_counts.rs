//! The totals a save keeps of its done items, after an edit of the items.

use crate::save_layout::annotated::{AnnotatedField, AnnotatedLayout};
use crate::prelude::*;
use super::save_fields::SaveFields;
use super::schema::{ProgressCategory, ProgressLayout};
use super::state::{ItemState, StateSpec};

/// What an edit makes of a total that the save keeps itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettledTotal
{
    pub path: String,
    /// What to write there, when it is not what the edited save has.
    pub value: Option<String>,
    /// What to tell the user of a total they edited themselves.
    pub note: Option<String>,
}

/// The items that one total counts, before and after an edit.
#[derive(Default)]
struct CountedItems
{
    then: i64,
    now: i64,
    /// How many of them the edited save does not tell.
    unknown: i64,
    /// How many the checklist has of them.
    listed: i64,
    is_changed: bool,
    /// The total counts these items alone.
    is_their_own: bool,
}

impl CountedItems
{
    fn take_in(&mut self, category: &ProgressCategory, before: &AnnotatedLayout, after: &AnnotatedLayout)
    {
        let (then, now) = (item_states(category, before), item_states(category, after));
        let count = |states: &[Option<bool>], wanted: Option<bool>| {
            return i64::try_from(states.iter().filter(|state| return **state == wanted).count()).unwrap_or(i64::MAX);
        };
        self.then = self.then.saturating_add(count(&then, Some(true)));
        self.now = self.now.saturating_add(count(&now, Some(true)));
        self.unknown = self.unknown.saturating_add(count(&now, None));
        self.listed = self.listed.saturating_add(i64::try_from(now.len()).unwrap_or(i64::MAX));
        self.is_changed |= then != now;
    }

    /// Whether the items can add up to `total`. The game may count more of them
    /// than the checklist has.
    fn fit(&self, total: i64) -> bool
    {
        let total = if self.is_their_own { total.min(self.listed) } else { total };
        return (self.now..=self.now.saturating_add(self.unknown)).contains(&total);
    }

    /// The total that `stored` becomes. It is moved with the items and not set,
    /// because it can count more than the records show. It is never below what
    /// they do show, so a total that was too low before is right again.
    fn follow(&self, stored: i64) -> i64
    {
        let moved = stored.saturating_add(self.now.saturating_sub(self.then)).max(0);
        return if self.is_their_own { moved.max(self.now) } else { moved };
    }
}

/// The totals that an edit of a save concerns: a category's own count
/// (`verify_count`), and the points of the game's percentage that its done items
/// are. The game adds one to a total when an item is done, so a save with only the
/// item changed contradicts itself.
///
/// A total follows its items, whatever was edited beside them: one that was typed
/// stays only when the items can add up to it. Where the total alone was edited,
/// it is left as typed. Either way the user is told when the two do not agree.
pub fn settled_totals(
    progress: &ProgressLayout,
    before: &AnnotatedLayout,
    after: &AnnotatedLayout,
) -> Vec<SettledTotal>
{
    let mut settled = Vec::new();
    for (path, items) in counted_items(progress, before, after)
    {
        let (Some(old), Some(new)) = (field_at(before, &path), field_at(after, &path)) else
        {
            continue;
        };
        let (Some(stored), Some(held)) = (whole_number(&old.value), whole_number(&new.value)) else
        {
            continue;
        };
        let is_typed = old.raw_bytes != new.raw_bytes;
        let wanted = items.follow(stored);
        let done = items.now;
        if items.is_changed && wanted != held && !(is_typed && items.fit(held))
        {
            settled.push(SettledTotal {
                note: is_typed.then(|| {
                    return format!("`{path}` counts items of the checklist, so it was set to {wanted} and not to {held}");
                }),
                value: Some(wanted.to_string()),
                path,
            });
        }
        else if !items.is_changed && is_typed && !items.fit(held)
        {
            settled.push(SettledTotal {
                note: Some(format!(
                    "`{path}` counts items of the checklist: it is {held} now, and {done} of them are done in this save",
                )),
                value: None,
                path,
            });
        }
    }
    return settled;
}

fn counted_items(
    progress: &ProgressLayout,
    before: &AnnotatedLayout,
    after: &AnnotatedLayout,
) -> BTreeMap<String, CountedItems>
{
    let points = progress.game_percent_field.as_ref().filter(|_| return progress.game_percent_extract.is_none());
    let mut totals: BTreeMap<String, CountedItems> = BTreeMap::new();
    for category in progress.categories.iter().filter(|category| return category.companion.is_none())
    {
        if let StateSpec::PerItem { verify_count: Some(field), .. } = &category.state
        {
            let items = totals.entry(field.clone()).or_insert_with(|| return CountedItems { is_their_own: true, ..CountedItems::default() });
            items.take_in(category, before, after);
        }
        if let Some(field) = points.filter(|_| return category.counts_toward_game_percent)
        {
            let items = totals.entry(field.clone()).or_default();
            items.is_their_own = false;
            items.take_in(category, before, after);
        }
    }
    return totals;
}

/// The items of a category as their own fields have them. Those that a save of
/// this game has no record of are left out.
fn item_states(category: &ProgressCategory, annotated: &AnnotatedLayout) -> Vec<Option<bool>>
{
    let states = match &category.state
    {
        StateSpec::PerItem { states, .. } => states,
        StateSpec::ByHand => return vec![None; category.items.len()],
        StateSpec::Count { field, .. } =>
        {
            let count = field_at(annotated, field).and_then(|stored| return stored.value.as_i64()).unwrap_or(0);
            let is_done = |index: usize| return i64::try_from(index).is_ok_and(|index| return index < count);
            return (0..category.items.len()).map(|index| return Some(is_done(index))).collect();
        }
    };
    let searched = states.iter().flat_map(ItemState::searched_arrays).collect();
    let fields = SaveFields::new(annotated, &searched);
    return states
        .iter()
        .enumerate()
        .filter(|(index, state)| return !(category.optional.contains(index) && state.has_no_record(&fields)))
        .map(|(_, state)| return state.evaluate(&fields))
        .collect();
}

fn field_at<'a>(annotated: &'a AnnotatedLayout, path: &str) -> Option<&'a AnnotatedField>
{
    return annotated.fields.iter().find(|field| return field.path == path);
}

fn whole_number(value: &serde_json::Value) -> Option<i64>
{
    return value.as_i64().or_else(|| {
        let number = value.as_f64().filter(|number| return number.fract().total_cmp(&0.0).is_eq())?;
        return number.to_string().parse().ok();
    });
}
