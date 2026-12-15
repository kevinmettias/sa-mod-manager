//! The `progress.toml` schema (G8): categories, item definitions and state
//! expressions, strictly parsed with no game knowledge.

use crate::prelude::*;

/// A literal condition value declared in package data.
#[derive(Clone, Debug)]
pub(crate) enum ConditionValue
{
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
}

impl<'de> Deserialize<'de> for ConditionValue
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = toml::Value::deserialize(deserializer)?;
        return match value
        {
            toml::Value::Boolean(flag) => Ok(ConditionValue::Bool(flag)),
            toml::Value::Integer(number) => Ok(ConditionValue::Integer(number)),
            toml::Value::Float(number) => Ok(ConditionValue::Float(number)),
            toml::Value::String(text) => Ok(ConditionValue::String(text)),
            other =>
            {
                Err(serde::de::Error::custom(format!(
                    "expected a boolean, number or string, got {}",
                    other.type_str()
                )))
            }
        };
    }
}

impl ConditionValue
{
    pub(crate) fn matches(&self, value: &serde_json::Value) -> bool
    {
        return match self
        {
            ConditionValue::Bool(expected) => value.as_bool() == Some(*expected),
            ConditionValue::Integer(expected) =>
            {
                if value.as_i64() == Some(*expected)
                {
                    true
                }
                else
                {
                    value
                        .as_u64()
                        .and_then(|unsigned| i64::try_from(unsigned).ok())
                        == Some(*expected)
                }
            }
            ConditionValue::Float(expected) => value
                .as_f64()
                .is_some_and(|actual| actual.total_cmp(expected) == std::cmp::Ordering::Equal),
            ConditionValue::String(expected) => value.as_str() == Some(expected.as_str()),
        };
    }

    pub(crate) fn as_f64(&self) -> Option<f64>
    {
        return match self
        {
            ConditionValue::Integer(number) => number.to_string().parse::<f64>().ok(),
            ConditionValue::Float(number) => Some(*number),
            ConditionValue::Bool(_) | ConditionValue::String(_) => None,
        };
    }
}

/// Optional numeric category weight.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Weight(pub(crate) f64);

impl<'de> Deserialize<'de> for Weight
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = toml::Value::deserialize(deserializer)?;
        if let Some(integer) = value.as_integer()
        {
            let parsed = integer.to_string().parse::<f64>().map_err(serde::de::Error::custom)?;
            return Ok(Weight(parsed));
        }
        if let Some(float) = value.as_float()
        {
            return Ok(Weight(float));
        }
        return Err(serde::de::Error::custom("weight must be a number"));
    }
}

/// The declared state condition for a field or array element.
#[derive(Clone, Debug, Default)]
pub(crate) struct StateCondition
{
    pub(crate) equals: Option<ConditionValue>,
    pub(crate) at_least: Option<ConditionValue>,
    pub(crate) bit: Option<u8>,
}

impl StateCondition
{
    pub(crate) fn evaluate(&self, value: &serde_json::Value) -> Option<bool>
    {
        if let Some(bit) = self.bit
        {
            let integer = value
                .as_i64()
                .or_else(|| value.as_u64().and_then(|unsigned| i64::try_from(unsigned).ok()))?;
            let mask = 1i64.checked_shl(u32::from(bit))?;
            return Some(integer & mask != 0);
        }
        if let Some(equals) = &self.equals
        {
            return Some(equals.matches(value));
        }
        if let Some(at_least) = &self.at_least
        {
            let threshold = at_least.as_f64()?;
            let actual = value.as_f64()?;
            return Some(actual.total_cmp(&threshold) != std::cmp::Ordering::Less);
        }
        return Some(truthy_value(value));
    }
}

fn truthy_value(value: &serde_json::Value) -> bool
{
    return match value
    {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(flag) => *flag,
        serde_json::Value::Number(number) => number
            .as_f64()
            .is_some_and(|value| value.total_cmp(&0.0) != std::cmp::Ordering::Equal),
        serde_json::Value::String(text) => !text.is_empty(),
        serde_json::Value::Array(items) => !items.is_empty(),
        serde_json::Value::Object(map) => !map.is_empty(),
    };
}

/// Where each item's state comes from.
#[derive(Clone, Debug)]
pub(crate) enum StateSpec
{
    Field
    {
        path: String,
        condition: StateCondition,
    },
    Array
    {
        array: String,
        element_field: Option<String>,
        condition: StateCondition,
    },
    Count
    {
        field: String,
    },
}

/// One checklist item, with its stable id and display name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ProgressItem
{
    pub id: String,
    pub name: String,
}

/// One validated progress category.
#[derive(Clone, Debug)]
pub(crate) struct ProgressCategory
{
    pub id: String,
    pub name: String,
    pub items: Vec<ProgressItem>,
    pub state: StateSpec,
    pub weight: f64,
}

/// The validated progress data for one package.
#[derive(Clone, Debug)]
pub(crate) struct ProgressLayout
{
    pub game_percent_field: Option<String>,
    pub categories: Vec<ProgressCategory>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProgressFile
{
    game_percent: Option<GamePercentSchema>,
    #[serde(default, rename = "category")]
    categories: Vec<CategorySchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GamePercentSchema
{
    field: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CategorySchema
{
    id: String,
    name: String,
    items: ItemsSchema,
    state: StateSchema,
    weight: Option<Weight>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemsSchema
{
    count: Option<usize>,
    id_format: Option<String>,
    name_format: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StateSchema
{
    field: Option<String>,
    array: Option<String>,
    count_field: Option<String>,
    equals: Option<ConditionValue>,
    at_least: Option<ConditionValue>,
    bit: Option<u8>,
}

pub(crate) fn parse_progress(text: &str) -> Result<ProgressLayout, AppError>
{
    let parsed: ProgressFile = toml::from_str(text)
        .map_err(|err| AppError::Usage(format!("invalid progress.toml: {err}")))?;
    if parsed.categories.is_empty()
    {
        return Err(AppError::Usage(
            "progress.toml declares no [[category]] entries".to_string(),
        ));
    }
    let game_percent_field = match parsed.game_percent
    {
        Some(schema) =>
        {
            if schema.field.is_empty()
            {
                return Err(AppError::Usage(
                    "progress.toml `game_percent.field` is empty".to_string(),
                ));
            }
            Some(schema.field)
        }
        None => None,
    };
    let mut seen_ids = BTreeSet::new();
    let mut categories = Vec::with_capacity(parsed.categories.len());
    for schema in parsed.categories
    {
        let category = validate_category(&schema, &mut seen_ids)?;
        categories.push(category);
    }
    return Ok(ProgressLayout {
        game_percent_field,
        categories,
    });
}

fn validate_category(
    schema: &CategorySchema,
    seen_ids: &mut BTreeSet<String>,
) -> Result<ProgressCategory, AppError>
{
    if schema.id.is_empty() || schema.name.is_empty()
    {
        return Err(AppError::Usage(
            "progress.toml category needs a non-empty id and name".to_string(),
        ));
    }
    if !seen_ids.insert(schema.id.clone())
    {
        return Err(AppError::Usage(format!(
            "progress.toml duplicate category id `{}`",
            schema.id
        )));
    }
    let items = build_items(schema)?;
    let state = normalize_state(&schema.state, &schema.id)?;
    let weight = schema.weight.map_or(1.0, |weight| weight.0);
    if weight.total_cmp(&0.0) == std::cmp::Ordering::Less
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` has a negative weight",
            schema.id
        )));
    }
    return Ok(ProgressCategory {
        id: schema.id.clone(),
        name: schema.name.clone(),
        items,
        state,
        weight,
    });
}

fn build_items(schema: &CategorySchema) -> Result<Vec<ProgressItem>, AppError>
{
    let Some(count) = schema.items.count else
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` items need `count`",
            schema.id
        )));
    };
    if count == 0
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` items count must be positive",
            schema.id
        )));
    }
    let id_format = schema.items.id_format.as_deref().unwrap_or("");
    let name_format = schema.items.name_format.as_deref().unwrap_or(id_format);
    let mut items = Vec::with_capacity(count);
    for index in 0..count
    {
        let id = format_item(id_format, index).map_err(|reason| {
            AppError::Usage(format!(
                "progress.toml category `{}` id_format: {reason}",
                schema.id
            ))
        })?;
        let name = format_item(name_format, index).map_err(|reason| {
            AppError::Usage(format!(
                "progress.toml category `{}` name_format: {reason}",
                schema.id
            ))
        })?;
        items.push(ProgressItem { id, name });
    }
    return Ok(items);
}

pub(super) fn format_item(pattern: &str, index: usize) -> Result<String, String>
{
    let Some((prefix, rest)) = pattern.split_once('{') else
    {
        return Err(format!("`{pattern}` has no {{...}} placeholder"));
    };
    let Some((spec, suffix)) = rest.split_once('}') else
    {
        return Err(format!("`{pattern}` has an unclosed placeholder"));
    };
    let rendered = format_placeholder(spec, index)?;
    return Ok(format!("{prefix}{rendered}{suffix}"));
}

fn format_placeholder(spec: &str, index: usize) -> Result<String, String>
{
    if spec.is_empty()
    {
        return Ok(index.to_string());
    }
    let Some(rest) = spec.strip_prefix(':') else
    {
        return Err(format!("unsupported placeholder `{{{spec}}}`"));
    };
    let zero_padded = rest.starts_with('0');
    let width_text = rest.strip_prefix('0').unwrap_or(rest);
    if width_text.is_empty() || !width_text.chars().all(|character| character.is_ascii_digit())
    {
        return Err(format!("unsupported placeholder `{{{spec}}}`"));
    }
    let width = width_text
        .parse::<usize>()
        .map_err(|err| format!("placeholder width `{width_text}`: {err}"))?;
    if zero_padded
    {
        return Ok(format!("{index:0width$}"));
    }
    return Ok(format!("{index:width$}"));
}

fn normalize_state(state: &StateSchema, category_id: &str) -> Result<StateSpec, AppError>
{
    if state.equals.is_some() && state.at_least.is_some()
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{category_id}` state cannot set both `equals` and `at_least`"
        )));
    }
    if let Some(bit) = state.bit
    {
        if bit >= 64
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{category_id}` state `bit` must be below 64"
            )));
        }
    }
    let condition = StateCondition {
        equals: state.equals.clone(),
        at_least: state.at_least.clone(),
        bit: state.bit,
    };
    if let Some(count_field) = &state.count_field
    {
        if state.array.is_some()
            || state.field.is_some()
            || state.equals.is_some()
            || state.at_least.is_some()
            || state.bit.is_some()
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{category_id}` count_field state takes no other state keys"
            )));
        }
        if count_field.is_empty()
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{category_id}` count_field is empty"
            )));
        }
        return Ok(StateSpec::Count {
            field: count_field.clone(),
        });
    }
    if let Some(array) = &state.array
    {
        if array.is_empty()
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{category_id}` array state has an empty path"
            )));
        }
        if let Some(element_field) = &state.field
        {
            if element_field.is_empty()
            {
                return Err(AppError::Usage(format!(
                    "progress.toml category `{category_id}` array element field is empty"
                )));
            }
        }
        return Ok(StateSpec::Array {
            array: array.clone(),
            element_field: state.field.clone(),
            condition,
        });
    }
    let Some(path) = &state.field else
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{category_id}` state needs `field`, `array` or `count_field`"
        )));
    };
    if path.is_empty()
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{category_id}` field state has an empty path"
        )));
    }
    return Ok(StateSpec::Field {
        path: path.clone(),
        condition,
    });
}
