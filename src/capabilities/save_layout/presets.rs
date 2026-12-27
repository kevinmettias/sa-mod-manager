//! Presets: edits a package offers by name for one save format, such as full
//! health or every store owned.

use crate::prelude::*;
use super::annotated::{AnnotatedField, AnnotatedLayout, Confidence, Endian, FieldType};
use super::context::format_error;
use super::encode::encode_field_value;
use super::field_patterns::{any_element, declared_fields, path_matches};
use super::schema::{FormatSchema, Number, WhenSchema};

mod fitted;
#[cfg(test)]
mod tests;

pub(crate) use self::fitted::{FittedPreset, PresetChange, WantedValue};

/// One `[[format.preset]]` table.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PresetSchema
{
    pub(super) id: String,
    pub(super) name: String,
    pub(super) description: String,
    /// Only a save whose field holds the value is offered the preset.
    pub(super) when: Option<WhenSchema>,
    set: Vec<SetSchema>,
}

/// One entry of a preset's `set`: which fields, and what they get.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetSchema
{
    /// A field's path. `*` stands for one part of it, as in `cribs[*].name` or
    /// `skills.*`.
    field: String,
    to: Option<ToSchema>,
    /// The least the fields shall hold; more stays as it is.
    at_least: Option<Number>,
}

/// `to`: a value as the editor shows it, or `"max"` for the highest one the
/// field's own `edit` allows.
#[derive(Debug, PartialEq, Eq)]
enum ToSchema
{
    Max,
    Value(String),
}

impl<'de> Deserialize<'de> for ToSchema
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let refuse = || return serde::de::Error::custom("`to` is a number, true, false or \"max\"");
        return match toml::Value::deserialize(deserializer)?
        {
            toml::Value::Integer(number) => Ok(ToSchema::Value(number.to_string())),
            toml::Value::Float(number) if number.is_finite() => Ok(ToSchema::Value(number.to_string())),
            toml::Value::Boolean(is_set) => Ok(ToSchema::Value(is_set.to_string())),
            toml::Value::String(name) if name == "max" => Ok(ToSchema::Max),
            _ => Err(refuse()),
        };
    }
}

/// What a field gets from one entry of a preset.
struct Wanted
{
    /// The new value in the form [`AnnotatedField::shown`] has.
    value: String,
    /// A field that already holds as much or more is left alone.
    is_least: bool,
}

/// What a package offers, whether or not a save has a use for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct PresetText
{
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) description: String,
}

/// What the user is told of fields whose meaning is not verified, before they are written.
pub(crate) const UNPROVEN: &str = "documented, not yet checked in the game";

impl PresetSchema
{
    pub(super) fn text(&self) -> PresetText
    {
        return PresetText {
            id: self.id.clone(),
            name: self.name.clone(),
            description: self.description.clone(),
        };
    }

    /// The preset for one save, or `None` when nothing in the save is for it.
    pub(super) fn fit(&self, save: &AnnotatedLayout) -> Result<Option<FittedPreset>, AppError>
    {
        if self.when.as_ref().is_some_and(|when| return !when.holds_in(&save.fields))
        {
            return Ok(None);
        }
        // By place in the save, so that a later entry replaces an earlier one.
        let mut wanted: BTreeMap<usize, Wanted> = BTreeMap::new();
        for set in &self.set
        {
            for (index, field) in set.targets(&save.fields)
            {
                wanted.insert(index, set.wanted(field)?);
            }
        }
        if wanted.is_empty()
        {
            return Ok(None);
        }
        let mut values = Vec::new();
        for (index, wanted) in wanted
        {
            if let Some(field) = save.fields.get(index)
            {
                values.push(WantedValue {
                    address: field.path.clone(),
                    is_held: !wanted.changes(field, save.endian)?,
                    value: wanted.value,
                    is_least: wanted.is_least,
                    is_unproven: field.confidence != Confidence::Verified,
                });
            }
        }
        return Ok(Some(FittedPreset::new(self.text(), values)));
    }
}

impl SetSchema
{
    /// The editable fields the entry names, with their places in the list. A
    /// value outside the field's own bounds is none a preset may replace: it
    /// says that nothing is recorded, or that there is no end to it.
    fn targets<'f>(&'f self, fields: &'f [AnnotatedField]) -> impl Iterator<Item = (usize, &'f AnnotatedField)>
    {
        return fields.iter().enumerate().filter(|(_, field)| {
            return field.is_editable() && path_matches(&self.field, &field.path) && field.is_within_bounds();
        });
    }

    fn wanted(&self, field: &AnnotatedField) -> Result<Wanted, AppError>
    {
        let (value, is_least) = match (&self.to, &self.at_least)
        {
            (Some(ToSchema::Value(value)), None) => (value.clone(), false),
            (Some(ToSchema::Max), None) =>
            {
                let max = field.edit.as_ref().and_then(|edit| return edit.max.as_ref()).ok_or_else(|| {
                    return AppError::Usage(format!("`{}` has no highest value to set", field.path));
                })?;
                (field.shown_bound(max), true)
            }
            (None, Some(least)) => (least.0.to_string(), true),
            _ => return Err(AppError::Usage(format!("`{}` needs either `to` or `at_least`", self.field))),
        };
        let value = match (field.kind, value.as_str())
        {
            (FieldType::Bool8, "0") => "false".to_string(),
            (FieldType::Bool8, "1") => "true".to_string(),
            (FieldType::Bits, "false") => "0".to_string(),
            (FieldType::Bits, "true") => "1".to_string(),
            _ => value,
        };
        return Ok(Wanted { value, is_least });
    }
}

impl Wanted
{
    /// The bytes `field` would hold. Fails when the field does not take the value.
    fn encode(&self, field: &AnnotatedField, endian: Endian) -> Result<Vec<u8>, AppError>
    {
        let Some(bounds) = field.edit.as_ref().filter(|_| return field.is_editable()) else
        {
            return Err(AppError::Usage(format!("`{}` cannot be edited", field.path)));
        };
        if matches!(field.kind, FieldType::Ascii | FieldType::Utf16le | FieldType::Bytes)
        {
            return Err(AppError::Usage(format!("`{}` is no number and not yes or no", field.path)));
        }
        return encode_field_value(field, bounds, endian, &self.value, &field.raw_bytes);
    }

    fn changes(&self, field: &AnnotatedField, endian: Endian) -> Result<bool, AppError>
    {
        let encoded = self.encode(field, endian)?;
        let has_as_much = match (field.number(), self.value.parse::<f64>())
        {
            (Some(held), Ok(wanted)) => held.total_cmp(&wanted) != std::cmp::Ordering::Less,
            _ => false,
        };
        return Ok(encoded != field.raw_bytes && !(self.is_least && has_as_much));
    }
}

/// Refuse presets that name what the format does not have or allow.
pub(super) fn validate_presets(format: &FormatSchema) -> Result<(), AppError>
{
    if format.preset.is_empty()
    {
        return Ok(());
    }
    let declared = declared_fields(format);
    let mut ids = BTreeSet::new();
    for preset in &format.preset
    {
        let refuse = |reason: &str| return format_error(&format.id, &format!("preset `{}`: {reason}", preset.id));
        let is_word = |id: &str| {
            return id.starts_with(|first: char| return first.is_ascii_lowercase())
                && id.chars().all(|letter| return letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-');
        };
        if !is_word(&preset.id)
        {
            return Err(refuse("an id is made of small letters, digits and `-`, and starts with a letter"));
        }
        if !ids.insert(preset.id.as_str())
        {
            return Err(refuse("the id is used twice"));
        }
        for (key, text) in [("name", &preset.name), ("description", &preset.description)]
        {
            if text.trim().is_empty() || text.contains('\n')
            {
                return Err(refuse(&format!("`{key}` needs one line of text")));
            }
        }
        if preset.set.is_empty()
        {
            return Err(refuse("`set` names no field"));
        }
        for set in &preset.set
        {
            check_set(set, &declared, format.endian).map_err(|reason| return refuse(&reason))?;
        }
    }
    return Ok(());
}

fn check_set(set: &SetSchema, declared: &[AnnotatedField], endian: Endian) -> Result<(), String>
{
    let pattern = any_element(&set.field);
    let named: Vec<&AnnotatedField> = declared.iter().filter(|field| return path_matches(&pattern, &field.path)).collect();
    if named.is_empty()
    {
        let inside = declared.iter().find(|field| {
            let rest = field.path.strip_prefix(pattern.as_str());
            return rest.is_some_and(|rest| return rest.starts_with(['[', '.']));
        });
        return Err(match inside
        {
            Some(field) => format!("`{}` is no field; name what is in it, such as `{}`", set.field, field.path),
            None => format!("`{}` is no field of this format", set.field),
        });
    }
    let editable: Vec<&AnnotatedField> = named.into_iter().filter(|field| return field.is_editable()).collect();
    if editable.is_empty()
    {
        return Err(format!("`{}` is read-only", set.field));
    }
    for field in editable
    {
        set.wanted(field).and_then(|wanted| return wanted.encode(field, endian)).map_err(|err| {
            return match err
            {
                AppError::Usage(reason) | AppError::Tool(reason) => reason,
                other => other.to_string(),
            };
        })?;
    }
    return Ok(());
}
