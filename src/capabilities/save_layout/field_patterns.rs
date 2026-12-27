//! Paths with `*` in package data, which name many fields of a format at once.

use super::annotated::AnnotatedField;
use super::decode::{attributes_from_element, attributes_from_field, blank_field};
use super::schema::FormatSchema;

/// Every field the format declares, holding zeros. An array's elements stand
/// for one another, under the path `array[*]`.
pub(super) fn declared_fields(format: &FormatSchema) -> Vec<AnnotatedField>
{
    let mut declared: Vec<AnnotatedField> =
        format.field.iter().map(|field| return blank_field(&field.path, &attributes_from_field(field))).collect();
    for array in &format.array
    {
        let element = format!("{}[*]", array.path);
        if let Some(kind) = array.element.kind
        {
            declared.push(blank_field(&element, &attributes_from_element(&array.element, kind)));
        }
        for field in array.element.fields.iter().flatten()
        {
            declared.push(blank_field(&format!("{element}.{}", field.path), &attributes_from_field(field)));
        }
    }
    return declared;
}

/// `cribs[3].name` as `cribs[*].name`.
pub(super) fn any_element(path: &str) -> String
{
    let mut parts = path.split('[');
    let mut pattern = parts.next().unwrap_or_default().to_string();
    for part in parts
    {
        let (index, rest) = part.split_once(']').unwrap_or((part, ""));
        let is_number = !index.is_empty() && index.chars().all(|digit| return digit.is_ascii_digit());
        pattern.push('[');
        pattern.push_str(if is_number { "*" } else { index });
        pattern.push(']');
        pattern.push_str(rest);
    }
    return pattern;
}

/// Whether a path is one the pattern names. `*` is one or more characters of
/// one part, so it stops at `.`, `[` and `]`.
pub(super) fn path_matches(pattern: &str, path: &str) -> bool
{
    let Some((before, after)) = pattern.split_once('*') else
    {
        return pattern == path;
    };
    let Some(rest) = path.strip_prefix(before) else
    {
        return false;
    };
    let part = rest.find(['.', '[', ']']).unwrap_or(rest.len());
    return rest
        .char_indices()
        .map(|(at, letter)| return at.saturating_add(letter.len_utf8()))
        .take_while(|end| return *end <= part)
        .any(|end| return rest.get(end..).is_some_and(|tail| return path_matches(after, tail)));
}

/// `cribs[*].name` for the record that `path` is in: each `[*]` becomes the
/// number that stands at its place there. None when `path` has too few.
pub(super) fn in_same_record(pattern: &str, path: &str) -> Option<String>
{
    let mut numbers = path.split('[').skip(1).filter_map(|part| return part.split_once(']')).map(|(number, _)| return number);
    let mut parts = pattern.split("[*]");
    let mut found = parts.next()?.to_string();
    for part in parts
    {
        found.push('[');
        found.push_str(numbers.next()?);
        found.push(']');
        found.push_str(part);
    }
    return Some(found);
}
