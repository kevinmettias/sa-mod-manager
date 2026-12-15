//! The `save-layout.toml` schema (G3b): strict deserialization and structural
//! validation, with no game knowledge.

use crate::prelude::*;
use super::annotated::{Confidence, Endian, FieldType};

/// A TOML number kept in its stored form so integer edit bounds stay integers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Number(pub serde_json::Number);

impl Number
{
    pub(super) fn as_f64(&self) -> f64
    {
        return self.0.as_f64().unwrap_or_default();
    }
}

impl<'de> Deserialize<'de> for Number
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = toml::Value::deserialize(deserializer)?;
        return match value
        {
            toml::Value::Integer(integer) => Ok(Number(serde_json::Number::from(integer))),
            toml::Value::Float(float) => serde_json::Number::from_f64(float)
                .map(Number)
                .ok_or_else(|| serde::de::Error::custom("expected a finite number")),
            other =>
            {
                Err(serde::de::Error::custom(format!(
                    "expected a number, got {}",
                    other.type_str()
                )))
            }
        };
    }
}

/// Where a field, array or checksum store begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum LocationSchema
{
    Absolute(usize),
    Anchored { anchor: String, index: usize, plus: i64 },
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
        reject_unknown_keys(table, &["anchor", "index", "plus"], "location")?;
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
        return Ok(LocationSchema::Anchored {
            anchor: anchor.to_string(),
            index,
            plus,
        });
    }
    return Err("a location table needs `anchor` or `from_end`".to_string());
}

/// An array's element count: fixed, or read from another resolved field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CountSchema
{
    Fixed(usize),
    Field { field: String },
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
        reject_unknown_keys(table, &["field"], "count").map_err(serde::de::Error::custom)?;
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
        return Ok(CountSchema::Field {
            field: field.to_string(),
        });
    }
}

/// The exclusive end of a checksum's covered range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RangeEnd
{
    Offset(usize),
    FileEnd,
    StructEnd,
    Store,
}

impl<'de> Deserialize<'de> for RangeEnd
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = toml::Value::deserialize(deserializer)?;
        return match value
        {
            toml::Value::Integer(integer) =>
            {
                if integer < 0
                {
                    return Err(serde::de::Error::custom("a range end must not be negative"));
                }
                let offset = usize::try_from(integer)
                    .map_err(|_| serde::de::Error::custom("a range end is too large"))?;
                Ok(RangeEnd::Offset(offset))
            }
            toml::Value::String(name) => match name.as_str()
            {
                "file_end" => Ok(RangeEnd::FileEnd),
                "struct_end" => Ok(RangeEnd::StructEnd),
                "store" => Ok(RangeEnd::Store),
                other => Err(serde::de::Error::custom(format!(
                    "unknown range end `{other}`; expected file_end, struct_end, store or an offset"
                ))),
            },
            _ =>
            {
                Err(serde::de::Error::custom(
                    "a range end must be an offset or file_end, struct_end or store",
                ))
            }
        };
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LayoutFile
{
    #[serde(rename = "format")]
    pub(super) formats: Vec<FormatSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FormatSchema
{
    pub(super) id: String,
    #[serde(rename = "match")]
    pub(super) match_rule: MatchSchema,
    pub(super) struct_size: Option<usize>,
    pub(super) endian: Endian,
    #[serde(default)]
    pub(super) anchor: Vec<AnchorSchema>,
    pub(super) checksum: Option<ChecksumSchema>,
    #[serde(default)]
    pub(super) field: Vec<FieldSchema>,
    #[serde(default)]
    pub(super) array: Vec<ArraySchema>,
    #[serde(default)]
    pub(super) region: Vec<RegionSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MatchSchema
{
    pub(super) name_glob: Option<String>,
    pub(super) size: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AnchorSchema
{
    pub(super) id: String,
    pub(super) marker: String,
    pub(super) position: AnchorPosition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum AnchorPosition
{
    After,
    Before,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChecksumSchema
{
    pub(super) algorithm: ChecksumAlgorithm,
    pub(super) reflected: Option<bool>,
    pub(super) polynomial: Option<u32>,
    pub(super) init: Option<u32>,
    pub(super) xor_out: Option<u32>,
    pub(super) store: StoreSchema,
    pub(super) covers: CoversSchema,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum ChecksumAlgorithm
{
    Crc32,
    Sum32,
}

impl ChecksumAlgorithm
{
    pub(super) fn name(self) -> &'static str
    {
        return match self
        {
            ChecksumAlgorithm::Crc32 => "crc32",
            ChecksumAlgorithm::Sum32 => "sum32",
        };
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StoreSchema
{
    pub(super) at: LocationSchema,
    #[serde(rename = "type")]
    pub(super) kind: StoreType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(super) enum StoreType
{
    #[serde(rename = "u32")]
    U32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CoversSchema
{
    pub(super) from: usize,
    pub(super) to: RangeEnd,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EditSchema
{
    pub(super) min: Option<Number>,
    pub(super) max: Option<Number>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FieldSchema
{
    pub(super) path: String,
    pub(super) at: LocationSchema,
    #[serde(rename = "type")]
    pub(super) kind: FieldType,
    pub(super) scale: Option<Number>,
    pub(super) unit: Option<String>,
    pub(super) category: Option<String>,
    pub(super) description: Option<String>,
    pub(super) confidence: Option<Confidence>,
    pub(super) source: Option<String>,
    pub(super) edit: Option<EditSchema>,
    #[serde(default)]
    pub(super) in_file_name: bool,
    pub(super) length: Option<usize>,
    pub(super) bit_offset: Option<u8>,
    pub(super) bit_count: Option<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ArraySchema
{
    pub(super) path: String,
    pub(super) at: LocationSchema,
    pub(super) count: CountSchema,
    pub(super) stride: Option<usize>,
    pub(super) element: ElementSchema,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ElementSchema
{
    pub(super) fields: Option<Vec<FieldSchema>>,
    #[serde(rename = "type")]
    pub(super) kind: Option<FieldType>,
    pub(super) scale: Option<Number>,
    pub(super) unit: Option<String>,
    pub(super) category: Option<String>,
    pub(super) description: Option<String>,
    pub(super) confidence: Option<Confidence>,
    pub(super) source: Option<String>,
    pub(super) edit: Option<EditSchema>,
    #[serde(default)]
    pub(super) in_file_name: bool,
    pub(super) length: Option<usize>,
    pub(super) bit_offset: Option<u8>,
    pub(super) bit_count: Option<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RegionSchema
{
    pub(super) path: String,
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) category: Option<String>,
    pub(super) description: Option<String>,
    pub(super) source: Option<String>,
}

pub(super) fn parse_and_validate(text: &str) -> Result<LayoutFile, AppError>
{
    let parsed: LayoutFile = toml::from_str(text)
        .map_err(|err| AppError::Usage(format!("invalid save-layout.toml: {err}")))?;
    super::validation::validate_layout(&parsed)?;
    return Ok(parsed);
}

