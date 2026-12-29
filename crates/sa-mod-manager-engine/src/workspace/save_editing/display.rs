//! A field of a save in the words a person reads.

use crate::capabilities::save_layout::annotated::{AnnotatedField, AnnotatedLayout};
use crate::capabilities::save_sheet::{SaveSheet, sheet_of_package};
use crate::prelude::BTreeMap;
use super::route::SaveRoute;

/// The values the package names, as far as this save has them.
pub(super) fn sheet_of_save(route: &SaveRoute, annotated: &AnnotatedLayout) -> Option<SaveSheet>
{
    let sheet = sheet_of_package(&route.package.id).ok().flatten()?;
    let fields: BTreeMap<&str, &AnnotatedField> = annotated.fields.iter().map(|field| return (field.path.as_str(), field)).collect();
    return Some(sheet.of_save(|address| return fields.get(address).map(|field| return display_field(field))));
}

/// Render a decoded field value the way the human save commands print it.
pub fn display_value(value: &serde_json::Value) -> String
{
    return match value
    {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };
}

/// Render one annotated field, giving a scaled numeric field the decimal
/// places its scale declares (`scale = 0.01` prints `61791.00`).
pub fn display_field(field: &AnnotatedField) -> String
{
    return field.shown();
}
