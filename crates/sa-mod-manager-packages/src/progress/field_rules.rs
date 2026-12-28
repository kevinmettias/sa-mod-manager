//! `[[field_rule]]` in `progress.toml`: what the fields of a save have to be to
//! each other, and what a field is that the story sets itself.
//!
//! - `field`: the path of a field of the save's layout; one `*` stands for any
//!   characters.
//! - `at_least_field`, `at_most_field`: the field it must not be below or above. A
//!   `*` in it stands for what the `*` of `field` stood for.
//! - `after = ["category/item"]`: what has to be done before it is changed.
//! - with none of these: every change of the field is told, but not one that a
//!   mark takes along.
//! - `level`: `stops`, `risky` or `note`, and `reason`: why it matters.
//! - `when`: the saves it is for, as on a category.

use crate::save_layout::annotated::{AnnotatedField, AnnotatedLayout};
use crate::prelude::*;
use super::applies::AppliesWhen;
use super::change_check::FindingLevel;
use super::story::item_key;
use super::schema::ProgressCategory;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FieldRuleSchema
{
    field: String,
    at_least_field: Option<String>,
    at_most_field: Option<String>,
    #[serde(default)]
    after: Vec<String>,
    level: FindingLevel,
    reason: String,
    when: Option<AppliesWhen>,
}

/// One rule, with every item it names known.
#[derive(Clone, Debug)]
pub(super) struct FieldRule
{
    field: String,
    kind: RuleKind,
    pub(super) level: FindingLevel,
    pub(super) reason: String,
    when: Option<AppliesWhen>,
}

#[derive(Clone, Debug)]
enum RuleKind
{
    AtLeast(String),
    AtMost(String),
    /// Not changed before all of these are done, by their keys.
    After(Vec<String>),
    AnyChange,
}

impl FieldRuleSchema
{
    pub(super) fn resolve(&self, categories: &[ProgressCategory]) -> Result<FieldRule, String>
    {
        let named = |what: &str| return format!("field_rule for `{}` {what}", self.field);
        if self.field.is_empty() || self.reason.trim().is_empty()
        {
            return Err(named("needs a `field` and a `reason`"));
        }
        let kind = match (&self.at_least_field, &self.at_most_field, self.after.as_slice())
        {
            (Some(other), None, []) => RuleKind::AtLeast(other.clone()),
            (None, Some(other), []) => RuleKind::AtMost(other.clone()),
            (None, None, []) => RuleKind::AnyChange,
            (None, None, items) => RuleKind::After(items.to_vec()),
            _ => return Err(named("can have only one of `at_least_field`, `at_most_field` and `after`")),
        };
        if let RuleKind::AtLeast(other) | RuleKind::AtMost(other) = &kind
            && other.contains('*') && !self.field.contains('*')
        {
            return Err(named(&format!("has no `*` for the one in `{other}`")));
        }
        let is_known = |key: &&String| {
            return categories.iter().any(|category| return category.items.iter().any(|item| return item_key(&category.id, &item.id) == **key));
        };
        if let Some(unknown) = self.after.iter().find(|key| return !is_known(key))
        {
            return Err(named(&format!("names `{unknown}`, which is no item of the checklist")));
        }
        return Ok(FieldRule {
            field: self.field.clone(),
            kind,
            level: self.level,
            reason: self.reason.trim().to_string(),
            when: self.when.clone(),
        });
    }
}

/// A field that a rule found to be wrong after a change, where it was not before.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct BrokenRule
{
    /// The path of the field that the rule is about.
    pub(super) field: String,
    /// The other field it is held against.
    pub(super) other: Option<String>,
    /// What is wrong, as the first half of a sentence.
    pub(super) what: String,
}

/// The fields of a save before and after a change.
pub(super) struct FieldsThenAndNow<'a>
{
    then: BTreeMap<&'a str, &'a AnnotatedField>,
    now: BTreeMap<&'a str, &'a AnnotatedField>,
}

impl<'a> FieldsThenAndNow<'a>
{
    pub(super) fn new(then: &'a AnnotatedLayout, now: &'a AnnotatedLayout) -> Self
    {
        return Self { then: by_path(then), now: by_path(now) };
    }

    /// Whether the save says something else at `path` than before.
    pub(super) fn is_changed(&self, path: &str) -> bool
    {
        let value = |fields: &BTreeMap<&str, &'a AnnotatedField>| return fields.get(path).map(|field| return field.value.clone());
        return value(&self.then) != value(&self.now);
    }
}

fn by_path(annotated: &AnnotatedLayout) -> BTreeMap<&str, &AnnotatedField>
{
    let mut by_path = BTreeMap::new();
    for field in &annotated.fields
    {
        by_path.entry(field.path.as_str()).or_insert(field);
    }
    return by_path;
}

impl FieldRule
{
    /// What the rule has against the save as it is after a change. `left` tells
    /// the names of those of some items that are not done in it.
    pub(super) fn broken(&self, saves: (&AnnotatedLayout, &FieldsThenAndNow<'_>), left: impl Fn(&[String]) -> Vec<String>) -> Vec<BrokenRule>
    {
        let (before, fields) = saves;
        if self.when.as_ref().is_some_and(|when| return !when.holds(before))
        {
            return Vec::new();
        }
        let mut found = Vec::new();
        for (path, field) in &fields.now
        {
            let Some(star) = star_of(&self.field, path) else
            {
                continue;
            };
            let broken = match &self.kind
            {
                RuleKind::AtLeast(other) => pair_broken(fields, field, &other.replacen('*', star, 1), std::cmp::Ordering::Less),
                RuleKind::AtMost(other) => pair_broken(fields, field, &other.replacen('*', star, 1), std::cmp::Ordering::Greater),
                RuleKind::AnyChange if fields.is_changed(path) => Some((None, String::new())),
                RuleKind::After(items) if fields.is_changed(path) =>
                {
                    let left = left(items);
                    if left.is_empty() { None } else { Some((None, format!("{} is not done yet", left.join(", ")))) }
                }
                RuleKind::AnyChange | RuleKind::After(_) => None,
            };
            if let Some((other, what)) = broken
            {
                found.push(BrokenRule { field: (*path).to_string(), other, what });
            }
        }
        return found;
    }
}

/// Whether `field` stands to `other` now as it must not, and did not before.
fn pair_broken(
    fields: &FieldsThenAndNow<'_>,
    field: &AnnotatedField,
    other: &str,
    wrong: std::cmp::Ordering,
) -> Option<(Option<String>, String)>
{
    let stands = |in_save: &BTreeMap<&str, &AnnotatedField>| -> Option<std::cmp::Ordering> {
        let number = |path: &str| return in_save.get(path).and_then(|field| return field.value.as_f64());
        return Some(number(&field.path)?.total_cmp(&number(other)?));
    };
    if stands(&fields.now)? != wrong || stands(&fields.then) == Some(wrong)
    {
        return None;
    }
    let limit = fields.now.get(other).map(|other| return other.shown()).unwrap_or_default();
    let side = if wrong == std::cmp::Ordering::Less { "below" } else { "above" };
    return Some((Some(other.to_string()), format!("{} is {side} {limit}", field.shown())));
}

/// What the `*` of a pattern stands for in `path`, when the pattern fits it.
fn star_of<'p>(pattern: &str, path: &'p str) -> Option<&'p str>
{
    let Some((start, end)) = pattern.split_once('*') else
    {
        return (pattern == path).then_some("");
    };
    return path.strip_prefix(start)?.strip_suffix(end);
}
