//! Evaluating a progress layout against an annotated save and producing the
//! per-category and overall checklist report.

use crate::capabilities::save_layout::annotated::{AnnotatedField, AnnotatedLayout, UsedPackage};
use crate::prelude::*;
use super::marks::ManualMarks;
use super::schema::{
    GamePercentExtract, ProgressCategory, ProgressItem, ProgressLayout, StateCondition, StateSpec,
};

/// One category's checklist result.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct CategoryProgress
{
    pub id: String,
    pub name: String,
    pub done: usize,
    pub missing: usize,
    pub unknown: usize,
    pub total: usize,
    pub percent: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unknown_reason: Option<String>,
    pub missing_items: Vec<ProgressItem>,
    pub unknown_items: Vec<ProgressItem>,
    #[serde(skip)]
    pub item_states: Vec<Option<bool>>,
}

/// The whole checklist report for one save.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProgressReport
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<UsedPackage>,
    pub game_percent: Option<serde_json::Value>,
    pub true_percent_by_item: f64,
    pub true_percent_by_category: f64,
    pub categories: Vec<CategoryProgress>,
}

/// Evaluate every category of `progress` against one annotated save.
pub(crate) fn evaluate_progress(
    progress: &ProgressLayout,
    annotated: &AnnotatedLayout,
    marks: &ManualMarks,
) -> ProgressReport
{
    let mut fields: BTreeMap<&str, &AnnotatedField> = BTreeMap::new();
    for field in &annotated.fields
    {
        fields.entry(field.path.as_str()).or_insert(field);
    }
    let mut categories = Vec::with_capacity(progress.categories.len());
    for category in &progress.categories
    {
        let evaluated = evaluate_category(category, &fields, marks);
        categories.push(evaluated);
    }
    let mut done_total = 0usize;
    let mut item_total = 0usize;
    let mut category_fraction_sum = 0.0f64;
    let mut category_weight_sum = 0.0f64;
    for category in &categories
    {
        done_total = done_total.saturating_add(category.done);
        item_total = item_total.saturating_add(category.total);
        let weight = progress
            .categories
            .iter()
            .find(|definition| definition.id == category.id)
            .map_or(1.0, |definition| definition.weight);
        let fraction = done_ratio(category.done, category.total);
        category_fraction_sum += fraction * weight;
        category_weight_sum += weight;
    }
    let true_percent_by_item = progress_percent(done_total, item_total);
    let true_percent_by_category = if category_weight_sum.total_cmp(&0.0) == std::cmp::Ordering::Equal
    {
        0.0
    }
    else
    {
        (category_fraction_sum / category_weight_sum) * 100.0
    };
    let game_percent = progress.game_percent_field.as_ref().and_then(|path| {
        let field = fields.get(path.as_str())?;
        return match progress.game_percent_extract
        {
            None => Some(field.value.clone()),
            Some(GamePercentExtract::Percent) => {
                extract_percent(&field.value).map(serde_json::Value::from)
            }
        };
    });
    return ProgressReport {
        package: annotated.package.clone(),
        game_percent,
        true_percent_by_item,
        true_percent_by_category,
        categories,
    };
}

fn evaluate_category(
    category: &ProgressCategory,
    fields: &BTreeMap<&str, &AnnotatedField>,
    marks: &ManualMarks,
) -> CategoryProgress
{
    if let StateSpec::Count { field } = &category.state
    {
        let total = category.items.len();
        let count = fields
            .get(field.as_str())
            .and_then(|field| return integer_from_value(&field.value))
            .and_then(|value| return usize::try_from(value).ok())
            .map(|value| return value.min(total));
        let done = count.unwrap_or(0);
        return CategoryProgress {
            id: category.id.clone(),
            name: category.name.clone(),
            done,
            missing: 0,
            unknown: total,
            total,
            percent: progress_percent(done, total),
            count,
            unknown_reason: Some("the save stores only a count".to_string()),
            missing_items: Vec::new(),
            unknown_items: category.items.clone(),
            item_states: vec![None; total],
        };
    }
    let mut done = 0usize;
    let mut missing_items = Vec::new();
    let mut unknown_items = Vec::new();
    let mut item_states = Vec::with_capacity(category.items.len());
    for (index, item) in category.items.iter().enumerate()
    {
        let mut state = item_state(category, index, fields);
        if state.is_none()
        {
            state = marks.get(&category.id, &item.id);
        }
        item_states.push(state);
        match state
        {
            Some(true) => done = done.saturating_add(1),
            Some(false) => missing_items.push(item.clone()),
            None => unknown_items.push(item.clone()),
        }
    }
    let total = category.items.len();
    return CategoryProgress {
        id: category.id.clone(),
        name: category.name.clone(),
        done,
        missing: missing_items.len(),
        unknown: unknown_items.len(),
        total,
        percent: progress_percent(done, total),
        count: None,
        unknown_reason: None,
        missing_items,
        unknown_items,
        item_states,
    };
}

fn item_state(
    category: &ProgressCategory,
    index: usize,
    fields: &BTreeMap<&str, &AnnotatedField>,
) -> Option<bool>
{
    return match &category.state
    {
        StateSpec::Field { path, condition } =>
        {
            let field = fields.get(path.as_str())?;
            evaluate_condition(condition, &field.value)
        }
        StateSpec::Array {
            array,
            element_field,
            condition,
        } =>
        {
            let path = match element_field
            {
                Some(subfield) => format!("{array}[{index}].{subfield}"),
                None => format!("{array}[{index}]"),
            };
            let field = fields.get(path.as_str())?;
            evaluate_condition(condition, &field.value)
        }
        StateSpec::Count { field } =>
        {
            let field = fields.get(field.as_str())?;
            let count = integer_from_value(&field.value)?;
            if count < 0
            {
                return Some(false);
            }
            let completed = usize::try_from(count).unwrap_or(usize::MAX);
            return Some(index < completed);
        }
    };
}

fn evaluate_condition(condition: &StateCondition, value: &serde_json::Value) -> Option<bool>
{
    return condition.evaluate(value);
}

fn extract_percent(value: &serde_json::Value) -> Option<f64>
{
    let text = value.as_str()?;
    for (index, character) in text.char_indices()
    {
        if character != '%'
        {
            continue;
        }
        let prefix = text.get(..index)?;
        let mut start = prefix.len();
        for (offset, digit) in prefix.char_indices().rev()
        {
            let is_number = digit.is_ascii_digit() || digit == '.' || digit == '-';
            if !is_number
            {
                break;
            }
            start = offset;
        }
        let number = prefix.get(start..)?;
        if let Ok(parsed) = number.parse::<f64>()
        {
            if parsed.is_finite()
            {
                return Some(parsed);
            }
        }
    }
    return None;
}

fn integer_from_value(value: &serde_json::Value) -> Option<i64>
{
    if let Some(integer) = value.as_i64()
    {
        return Some(integer);
    }
    if let Some(float) = value.as_f64()
    {
        if float.total_cmp(&float.round()) == std::cmp::Ordering::Equal
        {
            return float.to_string().parse::<i64>().ok();
        }
    }
    return None;
}

fn done_ratio(done: usize, total: usize) -> f64
{
    if total == 0
    {
        return 0.0;
    }
    let numerator = f64::from(u32::try_from(done).unwrap_or(u32::MAX));
    let denominator = f64::from(u32::try_from(total).unwrap_or(u32::MAX));
    if denominator.total_cmp(&0.0) == std::cmp::Ordering::Equal
    {
        return 0.0;
    }
    return numerator / denominator;
}

fn progress_percent(done: usize, total: usize) -> f64
{
    return done_ratio(done, total) * 100.0;
}
