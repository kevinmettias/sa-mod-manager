//! Whether a field takes the value typed for it, asked before anything is
//! written, and what to say about fields whose meaning nobody has checked.

use super::super::super::window::{EditReview, SaveEditorLoaded, SaveEditorRow, StagedEdits};
use super::{FieldKind, resolve};
use crate::capabilities::save_layout::{UNPROVEN, encode_field_value};
use crate::prelude::AppError;

/// How many field names a line shows before it counts the rest.
const NAMED_FIELDS: usize = 4;

/// Look at the staged edits again when they have changed.
pub(super) fn review_edits(review: &mut EditReview, loaded: &SaveEditorLoaded, edits: &StagedEdits)
{
    if review.revision == Some(edits.revision())
    {
        return;
    }
    *review = EditReview {
        revision: Some(edits.revision()),
        count: loaded.count(edits.iter().map(|(address, _)| return address)),
        ..EditReview::default()
    };
    for (address, value) in edits.iter()
    {
        if let Some(problem) = value_problem(loaded, address, value)
        {
            review.problems.insert(address.to_string(), problem);
            add_once(&mut review.refused, loaded.called(address));
        }
        if loaded.row(address).is_some_and(|row| return row.is_unproven)
        {
            add_once(&mut review.unproven, loaded.called(address));
        }
    }
}

/// Fields that go along with each other have one name.
fn add_once(names: &mut Vec<String>, name: String)
{
    if !names.contains(&name)
    {
        names.push(name);
    }
}

/// Why a field does not take a value; `None` when it does.
pub(super) fn value_problem(loaded: &SaveEditorLoaded, address: &str, value: &str) -> Option<String>
{
    let Some(row) = loaded.row(address).filter(|row| return row.editable) else
    {
        return Some(format!("{address} cannot be edited"));
    };
    let staged = row.staged(value);
    let value = staged.as_deref().unwrap_or(&row.value);
    if let Some(package) = &loaded.package
    {
        // A row for each field, in the same order.
        let field = loaded.positions.get(address).and_then(|index| return package.annotated.fields.get(*index))?;
        let edit = field.edit.as_ref()?;
        let encoded = encode_field_value(field, edit, package.annotated.endian, value, &field.raw_bytes);
        return encoded.err().map(|error| return by_name(loaded, row, &field.path, &error));
    }
    return builtin_problem(loaded, row, value).or_else(|| return limit_problem(loaded, row, value));
}

/// Why the package's layout does not take a value that fits the field's type.
fn limit_problem(loaded: &SaveEditorLoaded, row: &SaveEditorRow, value: &str) -> Option<String>
{
    let field = row.limited.as_ref()?;
    let encoded = encode_field_value(field, field.edit.as_ref()?, loaded.raw.annotated.endian, value, &field.raw_bytes);
    return encoded.err().map(|error| return by_name(loaded, row, &field.path, &error));
}

/// The reason with the name the window has for the field, and not its `path`.
fn by_name(loaded: &SaveEditorLoaded, row: &SaveEditorRow, path: &str, error: &AppError) -> String
{
    return error.to_string().replace(&format!("field `{path}`"), &loaded.called(&row.address));
}

/// The built-in reader's own fields are bounded by their type alone.
fn builtin_problem(loaded: &SaveEditorLoaded, row: &SaveEditorRow, value: &str) -> Option<String>
{
    let needs = |what: &str| return Some(format!("{} takes {what}", loaded.called(&row.address)));
    let largest = match row.kind
    {
        FieldKind::Bool => return if matches!(value, "true" | "false" | "1" | "0") { None } else { needs("true or false") },
        FieldKind::F32 =>
        {
            let is_number = value.parse::<f32>().is_ok_and(f32::is_finite);
            return if is_number { None } else { needs("a number") };
        }
        FieldKind::I32 =>
        {
            let is_number = value.parse::<i32>().is_ok();
            return if is_number { None } else { needs(&format!("a whole number from {} to {}", i32::MIN, i32::MAX)) };
        }
        FieldKind::Text =>
        {
            let field = resolve(loaded.save.as_ref()?, &row.address).ok()?;
            // The last byte stays empty: it ends the text.
            let is_short = value.len() < field.text_len;
            return if is_short { None } else { needs(&format!("at most {} bytes of text", field.text_len.saturating_sub(1))) };
        }
        FieldKind::U8 => u32::from(u8::MAX),
        FieldKind::Bits(_, count) => u32::from(FieldKind::largest_of_bits(count)),
        FieldKind::U16 => u32::from(u16::MAX),
        FieldKind::U32 => u32::MAX,
    };
    let is_number = value.parse::<u32>().is_ok_and(|number| return number <= largest);
    return if is_number { None } else { needs(&format!("a whole number from 0 to {largest}")) };
}

/// The names of some fields, and how many more there are.
pub(super) fn field_names(names: &[String]) -> String
{
    let named = names.iter().take(NAMED_FIELDS).map(String::as_str).collect::<Vec<_>>().join(", ");
    let rest = names.len().saturating_sub(NAMED_FIELDS);
    return if rest == 0 { named } else { format!("{named} and {rest} more") };
}

/// What to say before fields are written that no one has checked in the game;
/// `None` when there are none.
pub(super) fn unproven_notice(names: &[String]) -> Option<String>
{
    if names.is_empty()
    {
        return None;
    }
    let mut state = UNPROVEN.to_string();
    if let Some(first) = state.get_mut(..1)
    {
        first.make_ascii_uppercase();
    }
    return Some(format!("{state}: {}", field_names(names)));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_long_list_of_fields_is_cut_and_counted()
    {
        let names: Vec<String> = (0..6u8).map(|number| return format!("field{number}")).collect();
        assert_eq!(field_names(&names), "field0, field1, field2, field3 and 2 more");
        let first = names.get(..1).unwrap_or_default();
        assert_eq!(unproven_notice(first).as_deref(), Some("Documented, not yet checked in the game: field0"));
        assert_eq!(unproven_notice(&[]), None);
    }
}
