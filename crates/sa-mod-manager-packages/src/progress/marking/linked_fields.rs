//! The fields that the game writes together with an item, or with the last item
//! of a group.

use super::super::mark_schema::{LinkedField, LinkedValue, LinkedWrite, MarkRule};
use super::super::save_fields::{ElementMatch, element_path};
use super::super::schema::{ProgressCategory, ProgressLayout};
use super::super::state::ConditionValue;
use super::{MarkPlanner, Refusal, missing};

/// The items with the same list of fields that belong to all of them. Two groups
/// can share a total and not the flag beside it.
pub(super) struct LinkedGroup<'a>
{
    links: Vec<&'a LinkedWrite>,
    items: Vec<(&'a ProgressCategory, usize)>,
}

pub(super) fn linked_groups(progress: &ProgressLayout) -> Vec<LinkedGroup<'_>>
{
    let mut groups: Vec<LinkedGroup<'_>> = Vec::new();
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
            match groups.iter_mut().find(|known| return known.links == links)
            {
                Some(known) => known.items.push((category, index)),
                None => groups.push(LinkedGroup { links, items: vec![(category, index)] }),
            }
        }
    }
    return groups;
}

impl MarkPlanner<'_>
{
    /// Whether every item of each group is done.
    pub(super) fn finished(&self, groups: &[LinkedGroup<'_>]) -> Vec<bool>
    {
        return groups
            .iter()
            .map(|group| return group.items.iter().all(|(category, index)| return self.is_done(category, *index) == Ok(true)))
            .collect();
    }

    /// The linked fields that belong to a group of items, for every group that
    /// was finished, or is no longer. `before` is what [`Self::finished`] said
    /// then. A group whose fields cannot be written goes without all of them, and
    /// is returned with the reason.
    pub(super) fn finish_groups(&mut self, groups: &[LinkedGroup<'_>], before: &[bool]) -> Vec<(String, Refusal)>
    {
        let after = self.finished(groups);
        let mut left = Vec::new();
        for (group, (before, after)) in groups.iter().zip(before.iter().zip(after))
        {
            if *before == after
            {
                continue;
            }
            let outcome = self.all_or_nothing(|planner| {
                return group.links.iter().try_for_each(|linked| return planner.write_link(linked, None, None, after, 1));
            });
            if let Err(reason) = outcome
            {
                let name = group.items.first().map_or("", |(category, _)| return category.name.as_str());
                left.push((name.to_string(), reason));
            }
        }
        return left;
    }

    /// Take back what `write` wrote when it fails half-way.
    pub(super) fn all_or_nothing(
        &mut self,
        write: impl FnOnce(&mut Self) -> Result<(), Refusal>,
    ) -> Result<(), Refusal>
    {
        let values = self.fields.take_writes();
        self.fields.put_writes(values.clone());
        let written = self.written.clone();
        let outcome = write(self);
        if outcome.is_err()
        {
            self.fields.put_writes(values);
            self.written = written;
        }
        return outcome;
    }

    /// The linked fields that belong to one item. `own` is the field that holds
    /// its state, when it is one. `steps` is how many items change with it: a
    /// field that is moved goes that many times as far.
    pub(super) fn write_linked(
        &mut self,
        rule: &MarkRule,
        record: Option<&str>,
        own: Option<&str>,
        done: bool,
        steps: u64,
    ) -> Result<(), Refusal>
    {
        for linked in rule.with.iter().filter(|linked| return !linked.all)
        {
            self.write_link(linked, record, own, done, steps)?;
        }
        return Ok(());
    }

    pub(super) fn write_link(
        &mut self,
        linked: &LinkedWrite,
        record: Option<&str>,
        own: Option<&str>,
        done: bool,
        steps: u64,
    ) -> Result<(), Refusal>
    {
        let path = self.link_path(linked, record)?;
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
            LinkedValue::Same(_) => self.copied(own.ok_or("its own number is not one field of the save")?, &path)?,
        };
        return self.write(&path, value, true);
    }

    /// Where a linked field is in this save.
    pub(super) fn link_path(&self, linked: &LinkedWrite, record: Option<&str>) -> Result<String, Refusal>
    {
        return match &linked.target
        {
            LinkedField::Path(path) => Ok(path.clone()),
            LinkedField::Sibling(name) => Ok(format!("{}.{name}", record.ok_or("several records of the save hold it")?)),
            LinkedField::Element { array, key_field, key, field } =>
            {
                let index = (array.as_str(), Some(key_field.as_str()));
                let ElementMatch::One(element) = self.fields.find_element(index, key) else
                {
                    return Err(format!("this save has no record in `{array}` that belongs to it"));
                };
                Ok(element_path(array, element, field.as_deref()))
            }
        };
    }

    /// Refuse an item whose number stands for something else in this save: that it
    /// is over for good, say.
    pub(super) fn check_own_numbers(&self, rule: &MarkRule, record: Option<&str>) -> Result<(), Refusal>
    {
        for linked in &rule.with
        {
            let LinkedValue::Same(Some(numbers)) = &linked.value else
            {
                continue;
            };
            let path = self.link_path(linked, record)?;
            let stored = self.fields.value(&path).ok_or_else(|| return missing(&path))?;
            if let Some(meaning) = numbers.other_meaning(stored)
            {
                return Err(meaning.to_string());
            }
        }
        return Ok(());
    }

    /// The number at `from` in the form that the field at `to` has.
    pub(super) fn copied(&self, from: &str, to: &str) -> Result<serde_json::Value, Refusal>
    {
        let number = self.fields.value(from).ok_or_else(|| return missing(from))?;
        let stored = self.fields.value(to).ok_or_else(|| return missing(to))?;
        let is_whole = |value: &serde_json::Value| return value.is_i64() || value.is_u64();
        if (is_whole(number) && is_whole(stored)) || (number.is_boolean() && stored.is_boolean())
        {
            return Ok(number.clone());
        }
        return number
            .as_f64()
            .filter(|_| return stored.is_f64())
            .map(serde_json::Value::from)
            .ok_or_else(|| return format!("`{to}` does not take the number of `{from}`"));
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
}
