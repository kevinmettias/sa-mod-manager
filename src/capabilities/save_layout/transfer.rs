//! Which values mean the same in another save of the format. Many records are
//! kept in the order the game made them, so the same path can be about another
//! thing there; and counts, handles and running scripts only fit their own save.

use crate::prelude::*;
use super::annotated::{AnnotatedField, AnnotatedLayout};
use super::context::format_error;
use super::field_patterns::{any_element, declared_fields, in_same_record, path_matches};
use super::schema::FormatSchema;
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// One `[[format.transfer]]` table.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TransferSchema
{
    /// Paths of the fields it is about, with `*` as in a preset.
    fields: Vec<String>,
    /// Paths of what has to hold the same value in both saves, such as the hash
    /// that names a record. `[*]` is the record the field is in.
    same: Option<Vec<String>>,
    /// The values belong to the save they are in.
    #[serde(default)]
    never: bool,
}

/// What has to be so for a value to mean the same in another save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Transfer
{
    /// Nothing: the path alone says what it is.
    Free,
    /// The same text in both saves: what the field's record is about.
    Same(Arc<str>),
    /// It never does.
    Never,
}

/// Stands between the values of [`Transfer::Same`].
const NEXT_VALUE: &str = "\u{1f}";

/// How each field of an interpreted save goes over to another one, in the order
/// of its fields. Where the package says nothing of a record, all that is
/// read-only in it has to be the same.
pub(super) fn transfers(format: &FormatSchema, save: &AnnotatedLayout) -> Vec<Transfer>
{
    let named = values_by_path(format, save);
    let read_only = read_only_values(save);
    return save.fields.iter().map(|field| return transfer(&format.transfer, field, &named, &read_only)).collect();
}

fn transfer(
    rules: &[TransferSchema],
    field: &AnnotatedField,
    named: &BTreeMap<&str, &AnnotatedField>,
    read_only: &BTreeMap<&str, Arc<str>>,
) -> Transfer
{
    let own: Vec<&TransferSchema> = rules.iter().filter(|rule| return rule.is_about(&field.path)).collect();
    if own.is_empty()
    {
        let record = record_of(&field.path).and_then(|record| return read_only.get(record));
        return record.map_or(Transfer::Free, |held| return Transfer::Same(Arc::clone(held)));
    }
    if own.iter().any(|rule| return rule.never)
    {
        return Transfer::Never;
    }
    let mut held = Vec::new();
    for path in own.iter().flat_map(|rule| return rule.same.iter().flatten())
    {
        let source = in_same_record(path, &field.path).and_then(|path| return named.get(path.as_str()).copied());
        // A field this save does not have is the same only where it is missing too.
        held.push(source.map_or_else(String::new, |source| return format!("={}", source.shown())));
    }
    return if held.is_empty() { Transfer::Free } else { Transfer::Same(held.join(NEXT_VALUE).into()) };
}

impl TransferSchema
{
    fn is_about(&self, path: &str) -> bool
    {
        return self.fields.iter().any(|pattern| return path_matches(pattern, path));
    }
}

/// The fields by path, when the format has rules that look one up.
fn values_by_path<'s>(format: &FormatSchema, save: &'s AnnotatedLayout) -> BTreeMap<&'s str, &'s AnnotatedField>
{
    if format.transfer.iter().all(|rule| return rule.same.as_ref().is_none_or(Vec::is_empty))
    {
        return BTreeMap::new();
    }
    return save.fields.iter().map(|field| return (field.path.as_str(), field)).collect();
}

/// What the read-only fields of each record hold that also has fields to edit.
fn read_only_values(save: &AnnotatedLayout) -> BTreeMap<&str, Arc<str>>
{
    let edited: BTreeSet<&str> =
        save.fields.iter().filter(|field| return field.is_editable()).filter_map(|field| return record_of(&field.path)).collect();
    let mut held: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for field in save.fields.iter().filter(|field| return !field.is_editable())
    {
        if let Some(record) = record_of(&field.path).filter(|record| return edited.contains(record))
        {
            held.entry(record).or_default().push(field.shown());
        }
    }
    return held.into_iter().map(|(record, held)| return (record, held.join(NEXT_VALUE).into())).collect();
}

/// `cribs[3]` of `cribs[3].name`; none for a value that is in no record.
fn record_of(path: &str) -> Option<&str>
{
    let (end, _) = path.rmatch_indices("].").next()?;
    return path.get(..=end);
}

/// Refuse rules that name what the format does not have.
pub(super) fn validate_transfers(format: &FormatSchema) -> Result<(), AppError>
{
    if format.transfer.is_empty()
    {
        return Ok(());
    }
    let declared = declared_fields(format);
    for rule in &format.transfer
    {
        let refuse = |reason: &str| return format_error(&format.id, &format!("`transfer` of `{}`: {reason}", rule.fields.join("`, `")));
        if rule.never == rule.same.is_some()
        {
            return Err(refuse("needs either `same` or `never = true`"));
        }
        if rule.fields.is_empty()
        {
            return Err(refuse("`fields` names no field"));
        }
        for pattern in &rule.fields
        {
            let general = any_element(pattern);
            let named: Vec<&AnnotatedField> = declared.iter().filter(|field| return path_matches(&general, &field.path)).collect();
            if named.is_empty()
            {
                return Err(refuse(&format!("`{pattern}` is no field of this format")));
            }
            for path in rule.same.iter().flatten()
            {
                let found = named.iter().all(|field| {
                    return in_same_record(path, &field.path)
                        .is_some_and(|path| return declared.iter().any(|field| return field.path == any_element(&path)));
                });
                if !found
                {
                    return Err(refuse(&format!("`{path}` of `same` is no field of this format that `{pattern}` leads to")));
                }
            }
        }
    }
    return Ok(());
}
