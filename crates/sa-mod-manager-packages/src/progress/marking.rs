//! Marking checklist items done or not done in a save: which fields that
//! writes, whether an item can be marked at all, and the check that the edited
//! save says what was asked and nothing became unreadable.

use crate::save_layout::annotated::{AnnotatedField, AnnotatedLayout, Confidence};
use crate::prelude::*;
use super::element_state::{ElementSearch, ElementState};
use super::item_fields::record_of;
use super::mark_schema::{LinkedField, LinkedValue, LinkedWrite, MarkList, MarkRule};
use super::marks::ManualMarks;
use super::report::{ProgressReport, evaluate_progress};
use super::save_fields::{ElementIndexKey, ElementMatch, SaveFields, element_path};
use super::schema::{ProgressCategory, ProgressLayout};
use super::state::{ConditionValue, ElementKey, ItemState, StateCondition, StateSpec};

/// One item to mark, by the ids of its category and of itself.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemMark
{
    pub category: String,
    pub item: String,
    pub done: bool,
}

/// One field to write, as the save editor takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldWrite
{
    pub path: String,
    pub value: String,
    /// The package says to write it, so it needs no `edit` of its own.
    pub is_declared: bool,
}

/// Why an item cannot be marked, for the user to read.
type Refusal = String;

/// What the marked items made of the rest of the checklist.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarkOutcome
{
    /// Items nobody asked for that now read differently, as `Category: item`,
    /// and whether they are done.
    pub followed: Vec<(String, bool)>,
}

/// The fields to write so that every item of `marks` reads as asked. Items that
/// already do are left alone, so the answer can be empty.
pub fn plan_marks(
    progress: &ProgressLayout,
    annotated: &AnnotatedLayout,
    marks: &[ItemMark],
) -> Result<Vec<FieldWrite>, AppError>
{
    let mut planner = MarkPlanner::new(progress, annotated);
    // Levels of one thing share a field: the highest is written last when they
    // are done, and the lowest when they no longer are.
    let mut ordered: Vec<(usize, usize, bool)> = Vec::with_capacity(marks.len());
    for mark in marks
    {
        let (category, item) = find_item(progress, mark)?;
        ordered.push((category, item, mark.done));
    }
    ordered.sort_by(|left, right| {
        let by_item = left.1.cmp(&right.1);
        return left.0.cmp(&right.0).then(left.2.cmp(&right.2)).then(if left.2 { by_item } else { by_item.reverse() });
    });
    for (category, item, done) in ordered
    {
        let Some(category) = progress.categories.get(category) else
        {
            continue;
        };
        planner.mark(category, item, done).map_err(|reason| {
            let name = category.items.get(item).map_or("", |item| return item.name.as_str());
            return AppError::Usage(format!("{}: {name} cannot be marked: {reason}", category.name));
        })?;
    }
    planner.finish_groups(progress)?;
    return Ok(planner.writes());
}

impl ProgressLayout
{
    /// The other fields that belong to the items an edit changed: the game keeps a
    /// counter, the entry that is counted and its percentage apart, and a save in
    /// which only one of them moved contradicts itself. What the edit wrote itself
    /// is left out.
    pub fn linked_writes(&self, before: &AnnotatedLayout, after: &AnnotatedLayout) -> Result<Vec<FieldWrite>, AppError>
    {
        // What the save holds is linked whether it counts yet or not, and nothing
        // moves with an edit that only lets it count.
        let always = self.counting_always();
        let (then, now) = (own_report(&always, before), own_report(&always, after));
        let mut marks = Vec::new();
        for (category, (then, now)) in self.categories.iter().zip(then.categories.iter().zip(&now.categories))
        {
            for (index, item) in category.items.iter().enumerate()
            {
                let was_done = then.item_states.get(index).copied().flatten();
                let is_done = now.item_states.get(index).copied().flatten();
                let rule = category.item_marks.get(&index).unwrap_or(&category.mark);
                if let (Some(was_done), Some(done)) = (was_done, is_done)
                    && was_done != done
                    && !rule.with.is_empty()
                {
                    marks.push(ItemMark { category: category.id.clone(), item: item.id.clone(), done });
                }
            }
        }
        if marks.is_empty()
        {
            return Ok(Vec::new());
        }
        let mut writes = plan_marks(&always, before, &marks)?;
        let stored = |annotated: &AnnotatedLayout, path: &str| {
            return annotated.fields.iter().find(|field| return field.path == path).map(|field| return field.raw_bytes.clone());
        };
        writes.retain(|write| return stored(before, &write.path) == stored(after, &write.path));
        return Ok(writes);
    }
}

/// What the save alone says of its items.
fn own_report(progress: &ProgressLayout, annotated: &AnnotatedLayout) -> ProgressReport
{
    return evaluate_progress(progress, annotated, &ManualMarks::default());
}

fn find_item(progress: &ProgressLayout, mark: &ItemMark) -> Result<(usize, usize), AppError>
{
    let unknown = || {
        return AppError::Usage(format!("the checklist has no item `{}:{}`", mark.category, mark.item));
    };
    let category = progress
        .categories
        .iter()
        .position(|category| return category.id == mark.category)
        .ok_or_else(unknown)?;
    let item = progress
        .categories
        .get(category)
        .and_then(|category| return category.items.iter().position(|item| return item.id == mark.item))
        .ok_or_else(unknown)?;
    return Ok((category, item));
}

/// Why each item of the checklist cannot be marked the other way round from what
/// the save says. An item that is missing here can be.
pub fn unmarkable_items(
    progress: &ProgressLayout,
    annotated: &AnnotatedLayout,
) -> BTreeMap<(String, String), String>
{
    let mut planner = MarkPlanner::new(progress, annotated);
    let mut refused = BTreeMap::new();
    for category in &progress.categories
    {
        for (index, item) in category.items.iter().enumerate()
        {
            planner.start_over();
            let outcome = match planner.is_done(category, index)
            {
                Ok(done) => planner.mark(category, index, !done),
                Err(reason) => Err(reason),
            };
            if let Err(reason) = outcome
            {
                refused.insert((category.id.clone(), item.id.clone()), reason);
            }
        }
    }
    return refused;
}

/// What makes a whole category done, or not done.
#[derive(Debug, Default)]
pub struct CategoryMarks
{
    /// Every item that the save says is the other way round and that can be marked.
    pub marks: Vec<ItemMark>,
    /// The items that would have to change too and cannot, each with its reason.
    pub left: Vec<(ItemMark, String)>,
}

/// What to mark to make a whole category done, or not done.
pub fn marks_of_category(
    progress: &ProgressLayout,
    annotated: &AnnotatedLayout,
    category: &str,
    done: bool,
) -> Result<CategoryMarks, AppError>
{
    let known = progress
        .categories
        .iter()
        .find(|known| return known.id == category)
        .ok_or_else(|| return AppError::Usage(format!("the checklist has no category `{category}`")))?;
    let mut planner = MarkPlanner::new(progress, annotated);
    let mut found = CategoryMarks::default();
    for (index, item) in known.items.iter().enumerate()
    {
        planner.start_over();
        let outcome = match planner.is_done(known, index)
        {
            Ok(is_done) if is_done == done => continue,
            Ok(_) => planner.mark(known, index, done),
            Err(reason) => Err(reason),
        };
        let mark = ItemMark { category: known.id.clone(), item: item.id.clone(), done };
        match outcome
        {
            Ok(_) => found.marks.push(mark),
            Err(reason) => found.left.push((mark, reason)),
        }
    }
    return Ok(found);
}

/// Refuse an edited save in which a marked item does not read as asked, or in
/// which an item that could be read no longer can.
pub fn check_marks(
    progress: &ProgressLayout,
    before: &AnnotatedLayout,
    after: &AnnotatedLayout,
    marks: &[ItemMark],
) -> Result<MarkOutcome, AppError>
{
    let wanted: BTreeMap<(&str, &str), bool> =
        marks.iter().map(|mark| return ((mark.category.as_str(), mark.item.as_str()), mark.done)).collect();
    let was = evaluate_progress(progress, before, &ManualMarks::default());
    let is = evaluate_progress(progress, after, &ManualMarks::default());
    let mut outcome = MarkOutcome::default();
    for (category, (was, is)) in progress.categories.iter().zip(was.categories.iter().zip(&is.categories))
    {
        for (item, (was, is)) in category.items.iter().zip(was.item_states.iter().zip(&is.item_states))
        {
            let name = || return format!("{}: {}", category.name, item.name);
            match (wanted.get(&(category.id.as_str(), item.id.as_str())), is)
            {
                (Some(wanted), Some(is)) if wanted == is => {}
                (Some(wanted), _) =>
                {
                    return Err(AppError::Usage(format!(
                        "{} would not read as {} after the edit, so nothing was written",
                        name(),
                        if *wanted { "done" } else { "not done" }
                    )));
                }
                (None, None) if was.is_some() =>
                {
                    return Err(AppError::Usage(format!(
                        "{} could not be read any more after the edit, so nothing was written",
                        name()
                    )));
                }
                (None, Some(is)) if was.is_some_and(|was| return was != *is) => outcome.followed.push((name(), *is)),
                (None, _) => {}
            }
        }
    }
    return Ok(outcome);
}

/// Works out the writes on a picture of the save that takes them in, so that
/// two items that share a field do not undo each other.
struct MarkPlanner<'a>
{
    fields: SaveFields<'a>,
    by_path: BTreeMap<&'a str, &'a AnnotatedField>,
    written: BTreeMap<String, bool>,
}

impl<'a> MarkPlanner<'a>
{
    fn new(progress: &'a ProgressLayout, annotated: &'a AnnotatedLayout) -> Self
    {
        let mut searched: BTreeSet<ElementIndexKey<'_>> = BTreeSet::new();
        for category in progress.categories.iter().filter(|category| return category.companion.is_none())
        {
            if let StateSpec::PerItem { states, .. } = &category.state
            {
                searched.extend(states.iter().filter_map(ItemState::searched_array));
            }
            searched.extend(category.mark_rules().flat_map(MarkRule::searched_arrays));
        }
        let mut by_path = BTreeMap::new();
        for field in &annotated.fields
        {
            by_path.entry(field.path.as_str()).or_insert(field);
        }
        return Self {
            fields: SaveFields::new(annotated, &searched),
            by_path,
            written: BTreeMap::new(),
        };
    }

    fn start_over(&mut self)
    {
        let _ = self.fields.take_writes();
        self.written.clear();
    }

    /// The fields whose value is another one now.
    fn writes(&self) -> Vec<FieldWrite>
    {
        return self
            .written
            .iter()
            .filter_map(|(path, is_declared)| {
                let value = self.fields.value(path)?;
                let changed = self.by_path.get(path.as_str()).is_some_and(|field| return field.value != *value);
                return changed.then(|| {
                    return FieldWrite { path: path.clone(), value: value.to_string(), is_declared: *is_declared };
                });
            })
            .collect();
    }

    /// Whether the item is done, or why the save cannot be asked.
    fn is_done(&self, category: &ProgressCategory, index: usize) -> Result<bool, Refusal>
    {
        if let Some(companion) = &category.companion
        {
            return Err(format!("it is kept in {companion}, beside the save"));
        }
        if let Some(reason) = category.why_not_counted(&self.fields)
        {
            return Err(reason);
        }
        let state = match &category.state
        {
            StateSpec::Count { field, in_order } =>
            {
                let count = self.integer(field)?;
                if !*in_order
                {
                    return Err("the save stores only how many are done, not which".to_string());
                }
                return Ok(i64::try_from(index).is_ok_and(|index| return index < count));
            }
            StateSpec::PerItem { states, .. } => states.get(index).ok_or("it has no state")?,
        };
        let done = match (state, &category.mark_rule(index).list)
        {
            // The list can have changed since it was indexed.
            (ItemState::Contains { value, .. }, Some(list)) => Some(!self.places_in(list, value)?.is_empty()),
            _ => state.evaluate(&self.fields),
        };
        return done.ok_or_else(|| return "this save has no record of it".to_string());
    }

    fn mark(&mut self, category: &ProgressCategory, index: usize, done: bool) -> Result<(), Refusal>
    {
        if let Some(reason) = category.why_not_counted(&self.fields)
        {
            return Err(reason);
        }
        self.write_item(category, index, done)?;
        if self.is_done(category, index)? != done
        {
            return Err("the package does not say how the save is to be written for that".to_string());
        }
        return Ok(());
    }

    fn write_item(&mut self, category: &ProgressCategory, index: usize, done: bool) -> Result<(), Refusal>
    {
        let rule = category.mark_rule(index);
        if let Some(reason) = &rule.never
        {
            return Err(reason.clone());
        }
        if self.is_done(category, index)? == done
        {
            return Ok(());
        }
        if let Some(reason) = rule.never_undone.as_ref().filter(|_| return !done)
        {
            return Err(reason.clone());
        }
        if let Some(need) = rule.needs.as_ref().filter(|_| return done)
        {
            let stored = self.fields.value(&need.field).ok_or_else(|| return missing(&need.field))?;
            if need.condition.evaluate(stored) != Some(true)
            {
                return Err(need.reason.clone());
            }
        }
        let states = match &category.state
        {
            StateSpec::Count { field, .. } =>
            {
                let number = if done { index.saturating_add(1) } else { index };
                let number = i64::try_from(number).map_err(|_| return "its number is too large")?;
                // The items before it are done with it, and those after it go with it.
                let steps = number.abs_diff(self.integer(field)?);
                self.write_own(field, serde_json::Value::from(number))?;
                return self.write_linked(rule, None, done, steps);
            }
            StateSpec::PerItem { states, .. } => states,
        };
        let state = states.get(index).ok_or("it has no state")?;
        let record = match state
        {
            ItemState::Field { path, condition } =>
            {
                self.write_state(path, condition, done, rule.declared(done))?;
                record_of(path).map(str::to_string)
            }
            ItemState::Element(element) => self.mark_element(element, rule, done)?,
            ItemState::Handle(handle) =>
            {
                let live = handle
                    .live_element(&self.fields)
                    .ok_or("the game has used its place in the save for something else since")?;
                let path = format!("{live}.{}", handle.removed_field);
                self.write_state(&path, &handle.removed, done, rule.declared(done))?;
                Some(live)
            }
            ItemState::Contains { value, .. } =>
            {
                let list = rule.list.as_ref().ok_or("the save keeps it in a list that is not edited")?;
                self.mark_in_list(list, value, done)?;
                None
            }
            ItemState::Exceeds { path, .. } if !rule.with.is_empty() => record_of(path).map(str::to_string),
            ItemState::Exceeds { .. } => return Err("it follows from other figures of the save".to_string()),
        };
        return self.write_linked(rule, record.as_deref(), done, 1);
    }

    /// Mark an item whose array element is found by a value, and return the
    /// element when it is a single one.
    fn mark_element(&mut self, element: &ElementState, rule: &MarkRule, done: bool) -> Result<Option<String>, Refusal>
    {
        let (keys, meets) = match &element.search
        {
            ElementSearch::One(key) => (std::slice::from_ref(key), done),
            // The element is the item while it is still to be had.
            ElementSearch::Gone(key) => (std::slice::from_ref(key), !done),
            ElementSearch::Any(keys) => (keys.as_slice(), done),
        };
        let mut found: Vec<usize> = Vec::new();
        for key in keys
        {
            found.extend(self.fields.elements_holding(element.index(), key).unwrap_or(&[]));
        }
        found.sort_unstable();
        found.dedup();
        if found.is_empty()
        {
            return Err("this save has no record of it".to_string());
        }
        if done && found.len() > 1
        {
            return Err("several records of the save can hold it, and only the game knows which".to_string());
        }
        for index in &found
        {
            let path = element_path(&element.array, *index, element.field.as_deref());
            if element.condition.evaluate(self.fields.value(&path).ok_or("this save has no record of it")?) != Some(meets)
            {
                self.write_state(&path, &element.condition, meets, rule.declared(done))?;
            }
        }
        return Ok(match found.as_slice()
        {
            [index] => Some(element_path(&element.array, *index, None)),
            _ => None,
        });
    }

    fn places_in(&self, list: &MarkList, value: &ElementKey) -> Result<Vec<usize>, Refusal>
    {
        let used = usize::try_from(self.integer(&list.count)?).unwrap_or(0);
        return Ok((0..used)
            .filter(|index| {
                let slot = self.fields.value(&element_path(&list.slots, *index, None));
                return slot.is_some_and(|slot| return slot.to_string() == value.as_json_text());
            })
            .collect());
    }

    /// Put `value` at the end of the list, or take it out and close the gap.
    fn mark_in_list(&mut self, list: &MarkList, value: &ElementKey, done: bool) -> Result<(), Refusal>
    {
        let used = usize::try_from(self.integer(&list.count)?).map_err(|_| return "the list's length cannot be read")?;
        if done
        {
            let value = serde_json::from_str(value.as_json_text()).map_err(|error| return error.to_string())?;
            let slot = element_path(&list.slots, used, None);
            if !self.by_path.contains_key(slot.as_str())
            {
                return Err("the save's list is full".to_string());
            }
            self.write(&slot, value, true)?;
            return self.write(&list.count, serde_json::Value::from(used.saturating_add(1)), true);
        }
        let gone = self.places_in(list, value)?;
        let mut kept = Vec::with_capacity(used);
        for index in (0..used).filter(|index| return !gone.contains(index))
        {
            let slot = element_path(&list.slots, index, None);
            kept.push(self.fields.value(&slot).cloned().ok_or("the save's list cannot be read")?);
        }
        let left = kept.len();
        kept.resize(used, serde_json::Value::from(0));
        for (index, value) in kept.into_iter().enumerate()
        {
            self.write(&element_path(&list.slots, index, None), value, true)?;
        }
        return self.write(&list.count, serde_json::Value::from(left), true);
    }

    /// The linked fields that belong to one item. `steps` is how many items
    /// change with it: a field that is moved goes that many times as far.
    fn write_linked(&mut self, rule: &MarkRule, record: Option<&str>, done: bool, steps: u64) -> Result<(), Refusal>
    {
        for linked in rule.with.iter().filter(|linked| return !linked.all)
        {
            self.write_link(linked, record, done, steps)?;
        }
        return Ok(());
    }

    /// The linked fields that belong to a group of items, for every group that
    /// was finished, or is no longer. Items with the same list of such fields
    /// are a group: two groups can share a total and not the flag beside it.
    fn finish_groups(&mut self, progress: &ProgressLayout) -> Result<(), AppError>
    {
        let mut groups: Vec<(Vec<&LinkedWrite>, Vec<(&ProgressCategory, usize)>)> = Vec::new();
        for category in progress.categories.iter().filter(|category| return category.companion.is_none())
        {
            for index in 0..category.items.len()
            {
                let links: Vec<&LinkedWrite> =
                    category.mark_rule(index).with.iter().filter(|linked| return linked.all).collect();
                if links.is_empty()
                {
                    continue;
                }
                match groups.iter_mut().find(|(known, _)| return *known == links)
                {
                    Some((_, items)) => items.push((category, index)),
                    None => groups.push((links, vec![(category, index)])),
                }
            }
        }
        let all_done = |planner: &Self, items: &[(&ProgressCategory, usize)]| {
            return items.iter().all(|(category, index)| return planner.is_done(category, *index) == Ok(true));
        };
        let after: Vec<bool> = groups.iter().map(|(_, items)| return all_done(self, items)).collect();
        let written = self.fields.take_writes();
        let before: Vec<bool> = groups.iter().map(|(_, items)| return all_done(self, items)).collect();
        self.fields.put_writes(written);
        for ((links, items), (before, after)) in groups.iter().zip(before.into_iter().zip(after))
        {
            if before == after
            {
                continue;
            }
            for linked in links
            {
                self.write_link(linked, None, after, 1).map_err(|reason| {
                    let name = items.first().map_or("", |(category, _)| return category.name.as_str());
                    return AppError::Usage(format!("{name} cannot be finished: {reason}"));
                })?;
            }
        }
        return Ok(());
    }

    fn write_link(&mut self, linked: &LinkedWrite, record: Option<&str>, done: bool, steps: u64) -> Result<(), Refusal>
    {
        let path = match &linked.target
        {
            LinkedField::Path(path) => path.clone(),
            LinkedField::Sibling(name) => format!("{}.{name}", record.ok_or("several records of the save hold it")?),
            LinkedField::Element { array, key_field, key, field } =>
            {
                let index = (array.as_str(), Some(key_field.as_str()));
                let ElementMatch::One(element) = self.fields.find_element(index, key) else
                {
                    return Err(format!("this save has no record in `{array}` that belongs to it"));
                };
                element_path(array, element, field.as_deref())
            }
        };
        let value = match &linked.value
        {
            LinkedValue::Set { done: value, undone } =>
            {
                let Some(value) = (if done { value } else { undone }).as_ref() else
                {
                    return Ok(());
                };
                self.fitting(&path, value)?
            }
            LinkedValue::Add(amount) => self.moved(&path, amount, done, steps)?,
        };
        return self.write(&path, value, true);
    }

    /// The field's value with `amount` added or taken off `steps` times. It
    /// never goes below zero: the player can have used up what the item gave.
    fn moved(&self, path: &str, amount: &ConditionValue, done: bool, steps: u64) -> Result<serde_json::Value, Refusal>
    {
        let stored = self.fields.value(path).ok_or_else(|| return missing(path))?;
        let unfit = || return format!("`{path}` cannot follow it");
        if let (Some(stored), ConditionValue::Integer(amount)) = (stored.as_i64(), amount)
        {
            let far = i64::try_from(steps).ok().and_then(|steps| return amount.checked_mul(steps)).ok_or_else(unfit)?;
            let moved = if done { stored.checked_add(far) } else { stored.checked_sub(far) }.ok_or_else(unfit)?;
            return Ok(serde_json::Value::from(if stored >= 0 { moved.max(0) } else { moved }));
        }
        let stored = stored.as_f64().ok_or_else(unfit)?;
        let steps = serde_json::Value::from(steps).as_f64().ok_or_else(unfit)?;
        let far = amount.as_f64().ok_or_else(unfit)? * steps;
        let moved = if done { stored + far } else { stored - far };
        return Ok(serde_json::Value::from(moved.max(0.0)));
    }

    /// Make a field meet `condition`, or no longer meet it.
    fn write_state(
        &mut self,
        path: &str,
        condition: &StateCondition,
        meets: bool,
        declared: Option<&ConditionValue>,
    ) -> Result<(), Refusal>
    {
        if let Some(value) = declared
        {
            let value = self.fitting(path, value)?;
            return self.write(path, value, true);
        }
        let stored = self.fields.value(path).ok_or_else(|| return missing(path))?;
        let unclear = || return "the package does not say what the save holds then".to_string();
        let value = if let Some(bit) = condition.bit
        {
            let mask = 1i64.checked_shl(u32::from(bit)).ok_or_else(unclear)?;
            let number = stored.as_i64().ok_or_else(unclear)?;
            ConditionValue::Integer(if meets { number | mask } else { number & !mask })
        }
        else if let Some(equals) = &condition.equals
        {
            match (equals, meets)
            {
                (_, true) => equals.clone(),
                (ConditionValue::Bool(value), false) => ConditionValue::Bool(!value),
                (ConditionValue::Integer(value), false) if *value != 0 => ConditionValue::Integer(0),
                _ => return Err(unclear()),
            }
        }
        else if let Some(at_least) = &condition.at_least
        {
            match (at_least, meets)
            {
                (_, true) => at_least.clone(),
                (ConditionValue::Integer(value), false) => ConditionValue::Integer(value.saturating_sub(1)),
                _ => return Err(unclear()),
            }
        }
        else if stored.is_boolean() || stored.is_number()
        {
            ConditionValue::Integer(i64::from(meets))
        }
        else
        {
            return Err(unclear());
        };
        let value = self.fitting(path, &value)?;
        return self.write_own(path, value);
    }

    /// A declared value in the form that the field at `path` has.
    fn fitting(&self, path: &str, value: &ConditionValue) -> Result<serde_json::Value, Refusal>
    {
        let stored = self.fields.value(path).ok_or_else(|| return missing(path))?;
        let unfit = || return format!("`{path}` does not take the package's value for it");
        return match value
        {
            ConditionValue::Bool(flag) if stored.is_boolean() => Ok(serde_json::Value::from(*flag)),
            ConditionValue::Bool(flag) if stored.is_number() => Ok(serde_json::Value::from(i64::from(*flag))),
            ConditionValue::Integer(number @ (0 | 1)) if stored.is_boolean() => Ok(serde_json::Value::from(*number == 1)),
            ConditionValue::Integer(number) if stored.is_i64() || stored.is_u64() => Ok(serde_json::Value::from(*number)),
            ConditionValue::Integer(_) | ConditionValue::Float(_) if stored.is_f64() =>
            {
                Ok(serde_json::Value::from(value.as_f64().ok_or_else(unfit)?))
            }
            ConditionValue::String(text) if stored.is_string() => Ok(serde_json::Value::from(text.as_str())),
            _ => Err(unfit()),
        };
    }

    /// Write the item's own field, which the package has to have opened for
    /// edits.
    fn write_own(&mut self, path: &str, value: serde_json::Value) -> Result<(), Refusal>
    {
        let field = self.by_path.get(path).ok_or_else(|| return missing(path))?;
        let Some(edit) = field.edit.as_ref().filter(|_| return field.confidence != Confidence::Inferred) else
        {
            return Err("the place where the save keeps it is not edited".to_string());
        };
        let raw = value.as_f64().map(|value| return value / field.scale.unwrap_or(1.0));
        if raw.is_some_and(|raw| return !edit.allows(raw))
        {
            return Err("the package's limits for its field do not allow that value".to_string());
        }
        return self.write(path, value, false);
    }

    fn write(&mut self, path: &str, value: serde_json::Value, is_declared: bool) -> Result<(), Refusal>
    {
        if !self.by_path.contains_key(path)
        {
            return Err(missing(path));
        }
        self.fields.write(path, value);
        let declared = self.written.entry(path.to_string()).or_insert(false);
        *declared = *declared || is_declared;
        return Ok(());
    }

    fn integer(&self, path: &str) -> Result<i64, Refusal>
    {
        return self.fields.value(path).and_then(serde_json::Value::as_i64).ok_or_else(|| return missing(path));
    }
}

fn missing(path: &str) -> Refusal
{
    return format!("this save has no `{path}`");
}
