//! A field of a save in the words a person reads.

use crate::capabilities::save_layout::annotated::AnnotatedField;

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
