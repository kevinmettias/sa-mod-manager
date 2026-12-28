//! What belongs to the items that an edit of single fields changed. The game
//! keeps a counter, the entry that is counted and its percentage apart, and a
//! save in which only one of them moved contradicts itself.

use crate::prelude::*;
use crate::save_layout::annotated::{AnnotatedField, AnnotatedLayout};
use super::super::mark_schema::{LinkedValue, MarkRule, OwnNumbers};
use super::super::schema::{ProgressCategory, ProgressLayout};
use super::super::state::{ItemState, StateSpec};
use super::linked_fields::linked_groups;
use super::{FieldWrite, MarkPlanner, Refusal, in_writing_order};

/// What an edit takes along.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkedEdits
{
    /// The fields to write besides. None of them was edited itself.
    pub writes: Vec<FieldWrite>,
    /// The items whose own field was edited alone, as `Category: item`, and why.
    pub left: Vec<(String, String)>,
    /// The items that say one thing and a field that belongs to them another,
    /// because both or the field was edited, and which field that is.
    pub at_odds: Vec<(String, String)>,
}

/// A number of an item that the save keeps twice.
struct KeptTwice<'a>
{
    rule: &'a MarkRule,
    name: String,
    own: &'a str,
    second: String,
    numbers: Option<&'a OwnNumbers>,
}

impl ProgressLayout
{
    /// The other fields that belong to the items an edit changed. An item that
    /// cannot take its fields along goes without them, and the others do not.
    ///
    /// The items are read from their own fields alone: the totals of the save
    /// have not followed the edit yet, and would contradict them.
    pub fn linked_writes(&self, before: &AnnotatedLayout, after: &AnnotatedLayout) -> LinkedEdits
    {
        // What the save holds is linked whether it counts yet or not, and nothing
        // moves with an edit that only lets it count.
        let always = self.counting_always();
        let then = MarkPlanner::new(&always, before);
        let mut now = MarkPlanner::new(&always, after);
        now.typed = edited_fields(&then, &now);
        if now.typed.is_empty()
        {
            return LinkedEdits::default();
        }
        let mut left = now.carry_numbers(&always);
        for (category, index, done) in changed_items(&always, &then, &now)
        {
            if let Err(reason) = now.follow(category, index, done)
            {
                left.push((item_name(category, index), reason));
            }
        }
        let groups = linked_groups(&always);
        let finished = then.finished(&groups);
        left.extend(now.finish_groups(&groups, &finished));
        return LinkedEdits { writes: now.writes(), left, at_odds: now.items_at_odds(&always) };
    }
}

fn edited_fields<'a>(then: &MarkPlanner<'_>, now: &MarkPlanner<'a>) -> BTreeSet<&'a str>
{
    let is_edited = |path: &str, field: &AnnotatedField| {
        return then.by_path.get(path).is_some_and(|before| return before.raw_bytes != field.raw_bytes);
    };
    return now.by_path.iter().filter(|(path, field)| return is_edited(path, field)).map(|(path, _)| return *path).collect();
}

/// The items that read the other way round now, in the order they are written.
fn changed_items<'p>(
    progress: &'p ProgressLayout,
    then: &MarkPlanner<'_>,
    now: &MarkPlanner<'_>,
) -> Vec<(&'p ProgressCategory, usize, bool)>
{
    let mut changed = Vec::new();
    for (place, category) in progress.categories.iter().enumerate()
    {
        for index in 0..category.items.len()
        {
            if let (Ok(was_done), Ok(done)) = (then.is_done(category, index), now.is_done(category, index))
                && was_done != done
            {
                changed.push((place, index, done));
            }
        }
    }
    changed.sort_by(in_writing_order);
    return changed
        .into_iter()
        .filter_map(|(place, index, done)| return Some((progress.categories.get(place)?, index, done)))
        .collect();
}

fn item_name(category: &ProgressCategory, index: usize) -> String
{
    let item = category.items.get(index).map_or("", |item| return item.name.as_str());
    return format!("{}: {item}", category.name);
}

impl MarkPlanner<'_>
{
    /// Write what belongs to one item beside its own field, which was edited.
    fn follow(&mut self, category: &ProgressCategory, index: usize, done: bool) -> Result<(), Refusal>
    {
        let rule = category.mark_rule(index);
        // A number that is kept twice has been carried over already.
        let links = || return rule.with.iter().filter(|linked| return !linked.all && !matches!(linked.value, LinkedValue::Same(_)));
        if links().next().is_none()
        {
            return Ok(());
        }
        if let Some(reason) = rule.never_undone.as_ref().filter(|_| return !done)
        {
            return Err(reason.clone());
        }
        if done
        {
            self.check_need(rule)?;
        }
        let record = self.record_of_item(category, index);
        return self.all_or_nothing(|planner| {
            return links().try_for_each(|linked| return planner.write_link(linked, record.as_deref(), None, done, 1));
        });
    }

    /// The items of which an edited field holds what the game writes there when
    /// they are the other way round.
    fn items_at_odds(&self, progress: &ProgressLayout) -> Vec<(String, String)>
    {
        let mut found = Vec::new();
        for category in progress.categories.iter().filter(|category| return category.companion.is_none())
        {
            for index in 0..category.items.len()
            {
                for linked in category.mark_rule(index).with.iter().filter(|linked| return !linked.all)
                {
                    let LinkedValue::Set { done: Some(done), undone: Some(undone) } = &linked.value else
                    {
                        continue;
                    };
                    let Ok(path) = self.link_path(linked, self.record_of_item(category, index).as_deref()) else
                    {
                        continue;
                    };
                    let (Some(value), Ok(is_done)) = (self.fields.value(&path), self.is_done(category, index)) else
                    {
                        continue;
                    };
                    let (own, other) = if is_done { (done, undone) } else { (undone, done) };
                    if self.typed.contains(path.as_str()) && other.matches(value) && !own.matches(value)
                    {
                        let (is, was) = if is_done { ("done", "not done") } else { ("not done", "done") };
                        found.push((
                            item_name(category, index),
                            format!("it is {is}, and `{path}` was edited to what the game writes there when it is {was}"),
                        ));
                    }
                }
            }
        }
        return found;
    }

    /// Where the save keeps a number twice and one of the two was edited, give the
    /// other the same. Returns the items for which that is not so, with the reason.
    fn carry_numbers(&mut self, progress: &ProgressLayout) -> Vec<(String, String)>
    {
        let mut left = Vec::new();
        let kept = self.edited_numbers(progress, &mut left);
        // An item's own field first: it can have to pass a number on.
        let mut own_written: BTreeSet<&str> = BTreeSet::new();
        for number in &kept
        {
            if self.typed.contains(number.own) || own_written.contains(number.own) || !self.typed.contains(number.second.as_str())
            {
                continue;
            }
            match self.carry(number, &number.second, number.own)
            {
                Ok(()) =>
                {
                    own_written.insert(number.own);
                }
                Err(reason) => left.push((number.name.clone(), reason)),
            }
        }
        for number in &kept
        {
            let is_typed = self.typed.contains(number.own);
            if !is_typed && !own_written.contains(number.own)
            {
                continue;
            }
            let outcome = if !self.typed.contains(number.second.as_str())
            {
                self.carry(number, number.own, &number.second)
            }
            else if is_typed
            {
                self.check_alike(number)
            }
            else
            {
                Ok(())
            };
            if let Err(reason) = outcome
            {
                left.push((number.name.clone(), reason));
            }
        }
        return left;
    }

    /// Each number that is kept twice and was edited in one of its places. Several
    /// items can be steps of one number, which is then named after the first.
    fn edited_numbers<'p>(&self, progress: &'p ProgressLayout, left: &mut Vec<(String, String)>) -> Vec<KeptTwice<'p>>
    {
        let mut kept: Vec<KeptTwice<'p>> = Vec::new();
        for category in progress.categories.iter().filter(|category| return category.companion.is_none())
        {
            let StateSpec::PerItem { states, .. } = &category.state else
            {
                continue;
            };
            for (index, state) in states.iter().enumerate()
            {
                let ItemState::Field { path: own, .. } = state else
                {
                    continue;
                };
                let rule = category.mark_rule(index);
                for linked in &rule.with
                {
                    let LinkedValue::Same(numbers) = &linked.value else
                    {
                        continue;
                    };
                    let name = item_name(category, index);
                    let second = match self.link_path(linked, self.record_of_item(category, index).as_deref())
                    {
                        Ok(second) => second,
                        Err(reason) if self.typed.contains(own.as_str()) =>
                        {
                            left.push((name, reason));
                            continue;
                        }
                        Err(_) => continue,
                    };
                    let is_edited = self.typed.contains(own.as_str()) || self.typed.contains(second.as_str());
                    let is_known = kept.iter().any(|known| return known.own == own && known.second == second);
                    if is_edited && !is_known
                    {
                        kept.push(KeptTwice { rule, name, own, second, numbers: numbers.as_ref() });
                    }
                }
            }
        }
        return kept;
    }

    /// Give the field at `to` the number that is at `from`.
    fn carry(&mut self, number: &KeptTwice<'_>, from: &str, to: &str) -> Result<(), Refusal>
    {
        let value = self.copied(from, to)?;
        if self.fields.value(to) == Some(&value)
        {
            return Ok(());
        }
        if let (Some(numbers), Some(second)) = (number.numbers, self.fields.value(&number.second))
            && let Some(meaning) = numbers.other_meaning(second)
        {
            // Whoever typed it may have meant a number of the item.
            let is_typed = self.typed.contains(number.second.as_str());
            let range = || return format!("`{}` goes {}, and any other number says: {meaning}", number.second, numbers.in_words());
            return Err(if is_typed { range() } else { meaning.to_string() });
        }
        self.check_need(number.rule)?;
        if let Some(numbers) = number.numbers.filter(|numbers| return numbers.other_meaning(&value).is_some())
        {
            return Err(format!("`{}` goes {}", number.own, numbers.in_words()));
        }
        return self.write(to, value, true);
    }

    /// Both places were edited: they have to hold the same number.
    fn check_alike(&self, number: &KeptTwice<'_>) -> Result<(), Refusal>
    {
        if self.fields.value(&number.second) == Some(&self.copied(number.own, &number.second)?)
        {
            return Ok(());
        }
        return Err(format!("`{}` and `{}` are the same number, and were given different ones", number.own, number.second));
    }
}
