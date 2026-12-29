//! The annotated save layout produced by interpreting a save with its package
//! format data: fields, arrays, regions, checksum and unmapped byte ranges.

use crate::prelude::Serialize;

/// Byte order a format declares for its numeric fields and stored checksum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Endian
{
    Little,
    Big,
}

/// The value type a save field declares.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldType
{
    U8,
    U16,
    U32,
    I8,
    I16,
    I32,
    F32,
    Bool8,
    Bits,
    Ascii,
    Utf16le,
    Bytes,
}

impl FieldType
{
    /// Whether it holds a number without decimals.
    #[must_use]
    pub fn is_whole(self) -> bool
    {
        return matches!(
            self,
            FieldType::U8 | FieldType::U16 | FieldType::U32 | FieldType::I8 | FieldType::I16 | FieldType::I32 | FieldType::Bits
        );
    }

    /// The width of a fixed-size type, or `None` for a variable-size type.
    pub(crate) fn fixed_width(self) -> Option<usize>
    {
        return match self
        {
            FieldType::U8 | FieldType::I8 | FieldType::Bool8 => Some(1),
            FieldType::U16 | FieldType::I16 => Some(2),
            FieldType::U32 | FieldType::I32 | FieldType::F32 => Some(4),
            FieldType::Bits | FieldType::Ascii | FieldType::Utf16le | FieldType::Bytes => None,
        };
    }

    /// The type's declared name, as written in package data.
    pub fn name(self) -> &'static str
    {
        return match self
        {
            FieldType::U8 => "u8",
            FieldType::U16 => "u16",
            FieldType::U32 => "u32",
            FieldType::I8 => "i8",
            FieldType::I16 => "i16",
            FieldType::I32 => "i32",
            FieldType::F32 => "f32",
            FieldType::Bool8 => "bool8",
            FieldType::Bits => "bits",
            FieldType::Ascii => "ascii",
            FieldType::Utf16le => "utf16le",
            FieldType::Bytes => "bytes",
        };
    }

    /// Whether a `scale` factor applies to this type.
    pub(crate) fn is_numeric(self) -> bool
    {
        return matches!(
            self,
            FieldType::U8
                | FieldType::U16
                | FieldType::U32
                | FieldType::I8
                | FieldType::I16
                | FieldType::I32
                | FieldType::F32
                | FieldType::Bits
        );
    }
}

/// How well the package data's claim about a field is evidenced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence
{
    Verified,
    Documented,
    Inferred,
    #[default]
    Unknown,
}

/// A half-open byte range `[from, to)` in the effective save buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ByteRange
{
    pub from: usize,
    pub to: usize,
}

/// Edit bounds a field declares; absent bounds mean that side is unconstrained.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EditBounds
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<serde_json::Number>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<serde_json::Number>,
    /// The only numbers it takes; empty when it takes all between the bounds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub one_of: Vec<i64>,
}

impl EditBounds
{
    /// Whether a stored number lies inside the bounds.
    pub fn allows(&self, value: f64) -> bool
    {
        let is_below = |bound: &serde_json::Number| {
            return bound.as_f64().is_some_and(|bound| return value.total_cmp(&bound) == std::cmp::Ordering::Less);
        };
        let is_above = |bound: &serde_json::Number| {
            return bound.as_f64().is_some_and(|bound| return value.total_cmp(&bound) == std::cmp::Ordering::Greater);
        };
        return !self.min.as_ref().is_some_and(is_below) && !self.max.as_ref().is_some_and(is_above) && self.is_listed(value);
    }

    /// Whether it is one of the numbers the field takes, where it names them.
    #[must_use]
    pub fn is_listed(&self, value: f64) -> bool
    {
        // cast: allow the numbers that stand for things are small
        return self.one_of.is_empty() || self.one_of.iter().any(|number| return value.total_cmp(&(*number as f64)) == std::cmp::Ordering::Equal);
    }
}

/// The package that supplied the format used for one annotated layout.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UsedPackage
{
    pub id: String,
    pub version: String,
    pub content_identity: String,
}

/// One resolved field: its byte range, raw bytes, decoded value and metadata.
#[derive(Clone, Debug, Serialize)]
pub struct AnnotatedField
{
    pub path: String,
    pub offset: usize,
    pub length: usize,
    #[serde(rename = "type")]
    pub kind: FieldType,
    pub raw_bytes: Vec<u8>,
    pub value: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    pub unit: String,
    pub category: String,
    pub description: String,
    pub confidence: Confidence,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit: Option<EditBounds>,
    /// The field whose value keeps this one from being edited in this save,
    /// though the package opens it for edits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed_by: Option<String>,
    pub in_file_name: bool,
    /// Which bits of its bytes a `bits` field is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bits: Option<BitRange>,
}

/// Bits of a number, counted from its lowest one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct BitRange
{
    pub from: u32,
    pub count: u32,
}

impl BitRange
{
    /// The bits, when all of them lie in a 64-bit number.
    pub fn mask(self) -> Option<u64>
    {
        let end = self.from.checked_add(self.count).filter(|end| return *end <= u64::BITS)?;
        let unused = u64::BITS.checked_sub(end)?;
        let ones = u64::MAX.checked_shr(u64::BITS.checked_sub(self.count)?)?;
        let mask = ones.checked_shl(self.from)?;
        return (mask.leading_zeros() == unused).then_some(mask);
    }
}

/// One resolved array: the base offset, count and stride of its elements. The
/// stride is 0 where a byte holds several of them.
#[derive(Clone, Debug, Serialize)]
pub struct AnnotatedArray
{
    pub path: String,
    pub offset: usize,
    pub count: usize,
    pub stride: usize,
}

/// One named region that is not mapped field by field.
#[derive(Clone, Debug, Serialize)]
pub struct AnnotatedRegion
{
    pub path: String,
    pub from: usize,
    pub to: usize,
    pub category: String,
    pub description: String,
    pub source: String,
}

/// The resolved checksum declaration and its verification result.
#[derive(Clone, Debug, Serialize)]
pub struct AnnotatedChecksum
{
    pub algorithm: String,
    pub covers: ByteRange,
    pub store: ByteRange,
    pub stored: u32,
    pub recomputed: u32,
    pub verified: bool,
}

/// One located anchor marker occurrence selected by package data.
#[derive(Clone, Debug, Serialize)]
pub struct ResolvedAnchor
{
    pub id: String,
    pub index: usize,
    pub offset: usize,
}

/// The whole interpreted save: fields, arrays, regions, checksum and unmapped
/// byte ranges. Every consumer (field editor, raw view, progress, map) reads
/// this one structure.
#[derive(Clone, Debug, Serialize)]
pub struct AnnotatedLayout
{
    pub format: String,
    pub endian: Endian,
    pub file_size: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub struct_size: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<UsedPackage>,
    pub anchors: Vec<ResolvedAnchor>,
    pub fields: Vec<AnnotatedField>,
    pub arrays: Vec<AnnotatedArray>,
    pub regions: Vec<AnnotatedRegion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checksum: Option<AnnotatedChecksum>,
    pub unmapped_ranges: Vec<ByteRange>,
    /// Every value of the save is a field here. Where the package reads saves with
    /// a module of its own, that knows more of them than the layout describes.
    #[serde(skip)]
    pub lists_every_field: bool,
    /// The fields that the codec of the save writes along with a change by itself.
    #[serde(skip)]
    pub written_along: Vec<String>,
    /// The save does not agree with its own length, or two of its fields that are
    /// the same in a save that is whole are not.
    #[serde(skip)]
    pub is_not_whole: bool,
}

/// Told wherever something is read from a save that does not match itself.
const DOUBT: &str = "it does not match its own checksum or length, so it is damaged or was changed by another program: what is read here can be wrong";

impl AnnotatedLayout
{
    /// Why what the save says may be wrong, when it does not match itself.
    #[must_use]
    pub fn doubt(&self) -> Option<&'static str>
    {
        let is_doubted = self.is_not_whole || self.checksum.as_ref().is_some_and(|checksum| return !checksum.verified);
        return is_doubted.then_some(DOUBT);
    }

    /// Whether the codec of the save writes more than what was asked for: whatever
    /// else the game keeps about it. A module that edits the save itself is held to the
    /// fields it names, for the layout knows the others.
    #[must_use]
    pub fn has_codec_writing_along(&self) -> bool
    {
        return self.lists_every_field && !self.written_along.is_empty();
    }

    /// Whether the codec of the save may change this field along with another.
    #[must_use]
    pub fn is_written_along(&self, path: &str) -> bool
    {
        return self.written_along.iter().any(|pattern| return super::glob_matches(pattern, path));
    }

    /// Where the save is, and whether what it says can be believed.
    pub fn place_in_words(&self, place: String) -> String
    {
        return match self.doubt()
        {
            Some(doubt) => format!("{place} ({doubt})"),
            None => place,
        };
    }
}
