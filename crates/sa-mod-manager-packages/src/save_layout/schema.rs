//! The `save-layout.toml` schema (G3b): strict deserialization and structural
//! validation, with no game knowledge.

use crate::prelude::*;
use super::annotated::{AnnotatedField, Confidence, Endian, FieldType};
use super::presets::PresetSchema;
use super::transfer::TransferSchema;

mod location;
pub(super) use self::location::{AddTerm, CountSchema, LocationSchema};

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
    #[serde(default)]
    pub(super) route: bool,
    pub(super) struct_size: Option<usize>,
    pub(super) decode: Option<String>,
    /// The codec that encodes the decoded bytes again, so that they can be
    /// edited.
    pub(super) encode: Option<String>,
    /// The fields that the codec writes along with a change by itself, one `*` for
    /// any characters. With it, bytes that belong to no field are the codec's too.
    #[serde(default)]
    pub(super) written_along: Vec<String>,
    pub(super) endian: Endian,
    #[serde(default)]
    pub(super) anchor: Vec<AnchorSchema>,
    pub(super) checksum: Option<ChecksumSchema>,
    /// Two fields with the same value in every save that is whole, such as the
    /// checksum of the save and the one that the codec computed.
    pub(super) whole_when_same: Option<[String; 2]>,
    /// The field in which a save says how long its file is. A file of another
    /// length was cut off, or lost a part that a sum of its bytes does not miss.
    pub(super) size_in: Option<String>,
    #[serde(default)]
    pub(super) field: Vec<FieldSchema>,
    #[serde(default)]
    pub(super) array: Vec<ArraySchema>,
    #[serde(default)]
    pub(super) region: Vec<RegionSchema>,
    #[serde(default)]
    pub(super) preset: Vec<PresetSchema>,
    #[serde(default)]
    pub(super) transfer: Vec<TransferSchema>,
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
    /// A save need not have this part. What is placed by it is left out then.
    #[serde(default)]
    pub(super) optional: bool,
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
    /// Only these numbers, in place of `min` and `max`: each stands for a thing.
    #[serde(default)]
    pub(super) one_of: Vec<i64>,
    /// Only such a save takes the edit; every save can be read.
    pub(super) when: Option<WhenSchema>,
}

/// `when = { field = "<path>", equals = <integer> }`: only a save whose earlier
/// integer field holds the value has this part. Games that share one format,
/// such as a game and its episodes, are told apart this way. `at_least` in place
/// of `equals` is for a field that is 0 until there is something to say.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WhenSchema
{
    pub(super) field: String,
    equals: Option<i64>,
    at_least: Option<i64>,
}

impl WhenSchema
{
    /// Whether the integers read so far say that the save has the part.
    pub(super) fn holds(&self, integers: &BTreeMap<String, i64>) -> bool
    {
        return integers.get(&self.field).is_some_and(|number| return self.holds_for(*number));
    }

    /// The same of a save that was read already.
    pub(super) fn holds_in(&self, fields: &[AnnotatedField]) -> bool
    {
        let named = fields.iter().find(|field| return field.path == self.field);
        return named.and_then(AnnotatedField::stored_integer).is_some_and(|number| return self.holds_for(number));
    }

    /// Whether it says what the field has to hold, and only in one way.
    pub(super) fn is_whole(&self) -> bool
    {
        return self.equals.is_some() != self.at_least.is_some();
    }

    fn holds_for(&self, number: i64) -> bool
    {
        return self.equals.is_none_or(|wanted| return number == wanted) && self.at_least.is_none_or(|least| return number >= least);
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FieldSchema
{
    pub(super) path: String,
    pub(super) when: Option<WhenSchema>,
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
    pub(super) when: Option<WhenSchema>,
    pub(super) at: LocationSchema,
    pub(super) count: CountSchema,
    pub(super) stride: Option<usize>,
    /// The elements are bits that follow one another without a gap.
    #[serde(default)]
    pub(super) packed: bool,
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

