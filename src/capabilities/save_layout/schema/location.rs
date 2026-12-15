//! Location and count schema parsing for save-layout.toml.

use crate::prelude::*;

/// One field-relative offset addend: `field_value * mul`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::capabilities::save_layout) struct AddTerm
{
    pub(in crate::capabilities::save_layout) field: String,
    pub(in crate::capabilities::save_layout) mul: i64,
}

/// Where a field, array or checksum store begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::capabilities::save_layout) enum LocationSchema
{
    Absolute(usize),
    Anchored { anchor: String, index: usize, plus: i64, add: Vec<AddTerm> },
    FromEnd { from_end: usize },
}

fn parse_toml_usize(value: &toml::Value, label: &str) -> Result<usize, String>
{
    let Some(integer) = value.as_integer() else
    {
        return Err(format!("{label} must be an integer"));
    };
    if integer < 0
    {
        return Err(format!("{label} must not be negative"));
    }
    return usize::try_from(integer).map_err(|_| format!("{label} is too large"));
}

fn reject_unknown_keys(table: &toml::Table, allowed: &[&str], context: &str) -> Result<(), String>
{
    for key in table.keys()
    {
        if !allowed.contains(&key.as_str())
        {
            return Err(format!("unknown key `{key}` in {context}"));
        }
    }
    return Ok(());
}

impl<'de> Deserialize<'de> for LocationSchema
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = toml::Value::deserialize(deserializer)?;
        let parsed = parse_location_value(&value).map_err(serde::de::Error::custom)?;
        return Ok(parsed);
    }
}

fn parse_location_value(value: &toml::Value) -> Result<LocationSchema, String>
{
    if let Some(integer) = value.as_integer()
    {
        if integer < 0
        {
            return Err("a byte offset must not be negative".to_string());
        }
        let offset = usize::try_from(integer).map_err(|_| "a byte offset is too large".to_string())?;
        return Ok(LocationSchema::Absolute(offset));
    }
    let Some(table) = value.as_table() else
    {
        return Err("a location must be a byte offset or a table".to_string());
    };
    if table.contains_key("from_end")
    {
        reject_unknown_keys(table, &["from_end"], "location")?;
        let from_end_value = table
            .get("from_end")
            .ok_or_else(|| "location needs `from_end`".to_string())?;
        let from_end = parse_toml_usize(from_end_value, "location `from_end`")?;
        return Ok(LocationSchema::FromEnd { from_end });
    }
    if table.contains_key("anchor")
    {
        reject_unknown_keys(table, &["anchor", "index", "plus", "add"], "location")?;
        let anchor_value = table
            .get("anchor")
            .ok_or_else(|| "location needs `anchor`".to_string())?;
        let Some(anchor) = anchor_value.as_str() else
        {
            return Err("location `anchor` must be a string".to_string());
        };
        if anchor.is_empty()
        {
            return Err("location `anchor` must not be empty".to_string());
        }
        let index = match table.get("index")
        {
            Some(value) => parse_toml_usize(value, "location `index`")?,
            None => 0,
        };
        let plus = match table.get("plus")
        {
            Some(value) =>
            {
                value
                    .as_integer()
                    .ok_or_else(|| "location `plus` must be an integer".to_string())?
            }
            None => 0,
        };
        let add = parse_add_terms(table)?;
        return Ok(LocationSchema::Anchored {
            anchor: anchor.to_string(),
            index,
            plus,
            add,
        });
    }
    return Err("a location table needs `anchor` or `from_end`".to_string());
}

fn parse_add_terms(table: &toml::Table) -> Result<Vec<AddTerm>, String>
{
    let Some(value) = table.get("add") else
    {
        return Ok(Vec::new());
    };
    let Some(items) = value.as_array() else
    {
        return Err("location `add` must be an array of tables".to_string());
    };
    let mut terms = Vec::with_capacity(items.len());
    for item in items
    {
        let Some(term_table) = item.as_table() else
        {
            return Err("location `add` entries must be tables".to_string());
        };
        reject_unknown_keys(term_table, &["field", "mul"], "location add term")?;
        let field_value = term_table
            .get("field")
            .ok_or_else(|| "location add term needs `field`".to_string())?;
        let Some(field) = field_value.as_str() else
        {
            return Err("location add term `field` must be a string".to_string());
        };
        if field.is_empty()
        {
            return Err("location add term `field` must not be empty".to_string());
        }
        let mul = match term_table.get("mul")
        {
            Some(value) =>
            {
                value
                    .as_integer()
                    .ok_or_else(|| "location add term `mul` must be an integer".to_string())?
            }
            None => 1,
        };
        terms.push(AddTerm { field: field.to_string(), mul });
    }
    return Ok(terms);
}

/// An array's element count: fixed, or read from another resolved field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::capabilities::save_layout) enum CountSchema
{
    Fixed(usize),
    Field { field: String, divisor: usize },
    UntilNext { trailing: usize, divisor: usize },
}

impl<'de> Deserialize<'de> for CountSchema
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = toml::Value::deserialize(deserializer)?;
        if let Some(integer) = value.as_integer()
        {
            if integer < 0
            {
                return Err(serde::de::Error::custom("an array count must not be negative"));
            }
            let count = usize::try_from(integer)
                .map_err(|_| serde::de::Error::custom("an array count is too large"))?;
            return Ok(CountSchema::Fixed(count));
        }
        let Some(table) = value.as_table() else
        {
            return Err(serde::de::Error::custom(
                "a count must be an integer or `{ field = \"...\" }`",
            ));
        };
        if table.contains_key("until_next")
        {
            return parse_until_next_count(table);
        }
        reject_unknown_keys(table, &["field", "divisor"], "count").map_err(serde::de::Error::custom)?;
        let field_value = table
            .get("field")
            .ok_or_else(|| serde::de::Error::custom("count table needs `field`"))?;
        let Some(field) = field_value.as_str() else
        {
            return Err(serde::de::Error::custom("count `field` must be a string"));
        };
        if field.is_empty()
        {
            return Err(serde::de::Error::custom("count `field` must not be empty"));
        }
        let divisor = match table.get("divisor")
        {
            Some(value) =>
            {
                let Some(integer) = value.as_integer() else
                {
                    return Err(serde::de::Error::custom("count `divisor` must be an integer"));
                };
                if integer <= 0
                {
                    return Err(serde::de::Error::custom("count `divisor` must be positive"));
                }
                usize::try_from(integer)
                    .map_err(|_| serde::de::Error::custom("count `divisor` is too large"))?
            }
            None => 1,
        };
        return Ok(CountSchema::Field {
            field: field.to_string(),
            divisor,
        });
    }
}

fn parse_until_next_count<E: serde::de::Error>(table: &toml::Table) -> Result<CountSchema, E>
{
    reject_unknown_keys(table, &["until_next", "trailing", "divisor"], "count")
        .map_err(E::custom)?;
    let enabled = table
        .get("until_next")
        .and_then(toml::Value::as_bool)
        .ok_or_else(|| E::custom("count `until_next` must be a boolean"))?;
    if !enabled
    {
        return Err(E::custom("count `until_next` must be true"));
    }
    let trailing = match table.get("trailing")
    {
        Some(value) =>
        {
            let Some(integer) = value.as_integer() else
            {
                return Err(E::custom("count `trailing` must be an integer"));
            };
            if integer < 0
            {
                return Err(E::custom("count `trailing` must not be negative"));
            }
            usize::try_from(integer)
                .map_err(|_| E::custom("count `trailing` is too large"))?
        }
        None => 0,
    };
    let divisor = match table.get("divisor")
    {
        Some(value) =>
        {
            let Some(integer) = value.as_integer() else
            {
                return Err(E::custom("count `divisor` must be an integer"));
            };
            if integer <= 0
            {
                return Err(E::custom("count `divisor` must be positive"));
            }
            usize::try_from(integer)
                .map_err(|_| E::custom("count `divisor` is too large"))?
        }
        None => 1,
    };
    return Ok(CountSchema::UntilNext { trailing, divisor });
}
