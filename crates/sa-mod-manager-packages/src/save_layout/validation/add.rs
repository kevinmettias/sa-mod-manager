//! Validation of the references one part makes to an earlier integer field: the
//! `add` terms of an offset, and `when`.

use crate::prelude::*;
use super::super::annotated::FieldType;
use super::super::schema::{FormatSchema, LocationSchema, WhenSchema};
use super::format_error;

pub(super) fn collect_field_types(format: &FormatSchema) -> BTreeMap<&str, (usize, FieldType)>
{
    let mut fields = BTreeMap::new();
    for (index, field) in format.field.iter().enumerate()
    {
        fields
            .entry(field.path.as_str())
            .or_insert((index, field.kind));
    }
    return fields;
}

fn integer_field_kind(kind: FieldType) -> bool
{
    return matches!(
        kind,
        FieldType::U8
            | FieldType::U16
            | FieldType::U32
            | FieldType::I8
            | FieldType::I16
            | FieldType::I32
            | FieldType::Bits
    );
}

pub(super) struct AddScope<'a>
{
    pub(super) field_types: &'a BTreeMap<&'a str, (usize, FieldType)>,
    pub(super) current_field: Option<usize>,
}

pub(super) fn validate_location_add(
    format: &FormatSchema,
    location: &LocationSchema,
    scope: &AddScope<'_>,
    context: &str,
) -> Result<(), AppError>
{
    let LocationSchema::Anchored { add, .. } = location else
    {
        return Ok(());
    };
    for term in add
    {
        validate_earlier_integer(format, &term.field, scope, &format!("{context}: add term"))?;
    }
    return Ok(());
}

pub(super) fn validate_when(
    format: &FormatSchema,
    when: Option<&WhenSchema>,
    scope: &AddScope<'_>,
    context: &str,
) -> Result<(), AppError>
{
    return when.map_or(Ok(()), |when| {
        if !when.is_whole()
        {
            return Err(format_error(format, &format!("{context}: `when` needs either `equals` or `at_least`")));
        }
        return validate_earlier_integer(format, &when.field, scope, &format!("{context}: `when`"));
    });
}

/// `named` must be an integer field that is read before the part naming it.
fn validate_earlier_integer(
    format: &FormatSchema,
    named: &str,
    scope: &AddScope<'_>,
    context: &str,
) -> Result<(), AppError>
{
    let Some((index, kind)) = scope.field_types.get(named).copied() else
    {
        return Err(format_error(
            format,
            &format!("{context} references unknown field `{named}`"),
        ));
    };
    if !integer_field_kind(kind)
    {
        return Err(format_error(
            format,
            &format!("{context} references non-integer field `{named}`"),
        ));
    }
    if scope.current_field.is_some_and(|current| return index >= current)
    {
        return Err(format_error(
            format,
            &format!("{context} references field `{named}` that is not resolved before this location"),
        ));
    }
    return Ok(());
}
