//! Field values in the form a person reads and types them.

use super::annotated::{AnnotatedField, Confidence, FieldType};

impl AnnotatedField
{
    /// Whether an edit may change the field: it has bounds, and what it means
    /// is established.
    pub fn is_editable(&self) -> bool
    {
        return self.edit.is_some() && !matches!(self.confidence, Confidence::Inferred | Confidence::Unknown);
    }

    /// The value, with the decimal places a scaled number has (`scale = 0.01`
    /// shows `61791.00`).
    pub fn shown(&self) -> String
    {
        if let Some(scale) = self.usable_scale()
            && let Some(value) = self.value.as_f64()
        {
            return with_decimals(value, scale);
        }
        return match &self.value
        {
            serde_json::Value::String(text) => text.clone(),
            other => other.to_string(),
        };
    }

    /// A bound of the stored number, in the form of [`Self::shown`].
    pub fn shown_bound(&self, bound: &serde_json::Number) -> String
    {
        if let Some(scale) = self.usable_scale()
            && let Some(value) = bound.as_f64()
        {
            return with_decimals(value * scale, scale);
        }
        return bound.to_string();
    }

    /// The value as a number, in the units of [`Self::shown`]. Yes is 1.
    pub fn number(&self) -> Option<f64>
    {
        return self.value.as_f64().or_else(|| return self.value.as_bool().map(|is_set| return f64::from(u8::from(is_set))));
    }

    /// The whole number the file holds; none for text and fractions.
    pub(super) fn stored_integer(&self) -> Option<i64>
    {
        if self.kind == FieldType::F32
        {
            return None;
        }
        let Some(scale) = self.usable_scale() else
        {
            return self.value.as_i64();
        };
        return format!("{:.0}", self.value.as_f64()? / scale).parse().ok();
    }

    /// Whether the stored number is one that an edit may write. A number
    /// outside the field's bounds stands for something else, such as "not
    /// recorded" or "without end".
    pub fn is_within_bounds(&self) -> bool
    {
        let Some(edit) = self.edit.as_ref().filter(|_| return self.kind.is_numeric()) else
        {
            return true;
        };
        let stored = match self.stored_integer()
        {
            Some(integer) => integer.to_string().parse().ok(),
            None => self.stored_fraction(),
        };
        return stored.is_some_and(|stored| return edit.allows(stored));
    }

    /// The stored fraction in the few digits that name it: 0.85, and not the
    /// 0.8500000238 that is nearest to it in four bytes.
    fn stored_fraction(&self) -> Option<f64>
    {
        let stored = self.value.as_f64()? / self.usable_scale().unwrap_or(1.0);
        return stored.to_string().parse::<f32>().ok()?.to_string().parse().ok();
    }

    fn usable_scale(&self) -> Option<f64>
    {
        return self.scale.filter(|scale| return scale.is_finite() && *scale > 0.0);
    }
}

fn with_decimals(value: f64, scale: f64) -> String
{
    let places = format!("{scale:.10}");
    let places = places.trim_end_matches('0').trim_end_matches('.').split_once('.');
    return format!("{value:.*}", places.map_or(0, |(_, fraction)| return fraction.len()));
}

#[cfg(test)]
mod tests
{
    use super::super::annotated::EditBounds;
    use super::*;

    fn cents(value: serde_json::Value) -> AnnotatedField
    {
        return AnnotatedField {
            path: "cash".to_string(),
            offset: 0,
            length: 4,
            kind: FieldType::I32,
            raw_bytes: vec![0; 4],
            value,
            scale: Some(0.01),
            unit: String::new(),
            category: String::new(),
            description: String::new(),
            confidence: Confidence::Verified,
            source: String::new(),
            edit: Some(EditBounds { min: Some(0.into()), max: Some(250_050.into()), one_of: Vec::new() }),
            closed_by: None,
            in_file_name: false,
            bits: None,
        };
    }

    #[test]
    fn a_number_outside_its_own_bounds_is_told_from_the_others()
    {
        assert!(cents(serde_json::json!(2_500.5)).is_within_bounds());
        assert!(!cents(serde_json::json!(2_500.51)).is_within_bounds());
        assert!(!cents(serde_json::json!(-0.01)).is_within_bounds());

        let share = |value: f32| {
            return AnnotatedField {
                kind: FieldType::F32,
                scale: None,
                edit: Some(EditBounds { min: Some(0.into()), max: serde_json::Number::from_f64(0.85), one_of: Vec::new() }),
                ..cents(serde_json::json!(value))
            };
        };
        assert!(share(0.85).is_within_bounds(), "four bytes hold a little more than 0.85");
        assert!(!share(0.86).is_within_bounds());
    }

    #[test]
    fn a_scaled_number_and_its_bounds_are_shown_with_the_same_places()
    {
        let field = cents(serde_json::json!(61_791.0));
        assert_eq!(field.shown(), "61791.00");
        assert_eq!(field.shown_bound(&250_050.into()), "2500.50");
        assert_eq!(field.stored_integer(), Some(6_179_100));
    }

    #[test]
    fn a_field_without_bounds_or_with_an_uncertain_meaning_is_not_editable()
    {
        let mut field = cents(serde_json::json!(1.0));
        assert!(field.is_editable());
        field.confidence = Confidence::Unknown;
        assert!(!field.is_editable());
        field.confidence = Confidence::Documented;
        assert!(field.is_editable());
        field.edit = None;
        assert!(!field.is_editable());
    }
}
