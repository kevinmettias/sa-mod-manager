//! Validation of anchor-relative additive offset terms.

use crate::prelude::*;
use super::super::annotated::FieldType;
use super::super::schema::{FormatSchema, LocationSchema};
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
        let Some((index, kind)) = scope.field_types.get(term.field.as_str()).copied() else
        {
            return Err(format_error(
                format,
                &format!("{context}: add term references unknown field `{}`", term.field),
            ));
        };
        if !integer_field_kind(kind)
        {
            return Err(format_error(
                format,
                &format!(
                    "{context}: add term references non-integer field `{}`",
                    term.field
                ),
            ));
        }
        if scope.current_field.is_some_and(|current| index >= current)
        {
            return Err(format_error(
                format,
                &format!(
                    "{context}: add term references field `{}` that is not resolved before this location",
                    term.field
                ),
            ));
        }
    }
    return Ok(());
}
