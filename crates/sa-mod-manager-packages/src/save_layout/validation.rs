//! Structural validation of `save-layout.toml` data, with no game knowledge.

use crate::prelude::*;
use super::annotated::FieldType;

mod add;
mod overlap;
use self::add::{AddScope, collect_field_types, validate_location_add, validate_when};
use self::overlap::{ElementSpan, bit_mask, validate_element_overlaps};
use super::packed_bits::validate_packed;
use super::presets::validate_presets;
use super::transfer::validate_transfers;
use super::schema::{
    ArraySchema, ChecksumAlgorithm, ChecksumSchema, CountSchema, EditSchema, ElementSchema,
    FieldSchema, FormatSchema, LayoutFile, LocationSchema, Number, RangeEnd, StoreType,
};

/// The validated byte width of a scalar shape: `None` when the type reads to
/// its terminator and no explicit length was declared.
pub(super) struct ScalarWidth(pub(super) Option<usize>);

pub(super) struct ScalarShape<'a>
{
    pub(super) kind: FieldType,
    pub(super) scale: Option<&'a Number>,
    pub(super) edit: Option<&'a EditSchema>,
    pub(super) length: Option<usize>,
    pub(super) bit_offset: Option<u8>,
    pub(super) bit_count: Option<u8>,
}

pub(super) fn validate_layout(layout: &LayoutFile) -> Result<(), AppError>
{
    if layout.formats.is_empty()
    {
        return Err(AppError::Usage(
            "save-layout.toml declares no [[format]] entries".to_string(),
        ));
    }
    let mut ids = BTreeSet::new();
    let mut match_rules: BTreeMap<(Option<String>, Option<u64>), &str> = BTreeMap::new();
    for format in &layout.formats
    {
        if format.id.is_empty()
        {
            return Err(AppError::Usage("a format has an empty id".to_string()));
        }
        if !ids.insert(format.id.as_str())
        {
            return Err(AppError::Usage(format!(
                "duplicate format id `{}`",
                format.id
            )));
        }
        validate_format(format)?;
        let key = (
            format
                .match_rule
                .name_glob
                .as_ref()
                .map(|glob| return glob.to_ascii_lowercase()),
            format.match_rule.size,
        );
        if let Some(other) = match_rules.insert(key, format.id.as_str())
        {
            return Err(AppError::Usage(format!(
                "formats `{other}` and `{}` declare the same match rule",
                format.id
            )));
        }
    }
    return Ok(());
}

fn format_error(format: &FormatSchema, message: &str) -> AppError
{
    return AppError::Usage(format!("format `{}`: {message}", format.id));
}

fn validate_format(format: &FormatSchema) -> Result<(), AppError>
{
    let has_glob = format.match_rule.name_glob.as_deref().is_some_and(|glob| !glob.is_empty());
    let has_size = format.match_rule.size.is_some();
    if !has_glob && !has_size
    {
        return Err(format_error(
            format,
            "match needs `name_glob`, `size` or both",
        ));
    }
    let mut anchor_ids = BTreeSet::new();
    for anchor in &format.anchor
    {
        if anchor.id.is_empty()
        {
            return Err(format_error(format, "an anchor has an empty id"));
        }
        if !anchor_ids.insert(anchor.id.as_str())
        {
            return Err(format_error(
                format,
                &format!("duplicate anchor id `{}`", anchor.id),
            ));
        }
        if anchor.marker.is_empty() || !anchor.marker.is_ascii()
        {
            return Err(format_error(
                format,
                &format!("anchor `{}` needs a non-empty ASCII marker", anchor.id),
            ));
        }
    }
    let same = format.whole_when_same.iter().flatten().map(|path| return ("whole_when_same", path));
    for (key, path) in same.chain(format.size_in.iter().map(|path| return ("size_in", path)))
    {
        if !format.field.iter().any(|field| return field.path == *path)
        {
            return Err(format_error(format, &format!("{key} names `{path}`, which is no field")));
        }
    }
    if let Some(codec) = &format.decode
    {
        if codec.trim().is_empty()
        {
            return Err(format_error(format, "format `decode` codec id is empty"));
        }
    }
    if let Some(codec) = &format.encode
    {
        if codec.trim().is_empty()
        {
            return Err(format_error(format, "format `encode` codec id is empty"));
        }
        if format.decode.is_none()
        {
            return Err(format_error(format, "format `encode` needs `decode`: it encodes what that decoded"));
        }
    }
    else if format.route && !format.written_along.is_empty()
    {
        return Err(format_error(format, "format `written_along` needs `encode`: only a codec writes something along"));
    }
    if format.written_along.iter().any(|pattern| return pattern.trim_matches('*').is_empty())
    {
        return Err(format_error(format, "format `written_along` has a pattern without a name"));
    }
    let field_types = collect_field_types(format);
    let mut paths: BTreeSet<&str> = BTreeSet::new();
    if let Some(checksum) = &format.checksum
    {
        validate_checksum(format, checksum, &anchor_ids)?;
        let scope = AddScope {
            field_types: &field_types,
            current_field: None,
        };
        validate_location_add(format, &checksum.store.at, &scope, "checksum store")?;
    }
    for (index, field) in format.field.iter().enumerate()
    {
        let context = format!("field `{}`", field.path);
        validate_path(format, &field.path)?;
        if !paths.insert(field.path.as_str())
        {
            return Err(format_error(
                format,
                &format!("path `{}` is declared twice", field.path),
            ));
        }
        validate_field_common(format, &context, &field_shape(field))?;
        validate_location_ref(format, &field.at, &anchor_ids, &context)?;
        let scope = AddScope {
            field_types: &field_types,
            current_field: Some(index),
        };
        validate_location_add(format, &field.at, &scope, &context)?;
        validate_when(format, field.when.as_ref(), &scope, &context)?;
        let edit_when = field.edit.as_ref().and_then(|edit| return edit.when.as_ref());
        validate_when(format, edit_when, &scope, &format!("{context}: `edit`"))?;
    }
    for array in &format.array
    {
        validate_array(format, array, &anchor_ids, &field_types)?;
        if !paths.insert(array.path.as_str())
        {
            return Err(format_error(
                format,
                &format!("path `{}` is declared twice", array.path),
            ));
        }
    }
    for region in &format.region
    {
        if region.path.is_empty()
        {
            return Err(format_error(format, "a region has an empty path"));
        }
        if !paths.insert(region.path.as_str())
        {
            return Err(format_error(
                format,
                &format!("path `{}` is declared twice", region.path),
            ));
        }
        if region.from > region.to
        {
            return Err(format_error(
                format,
                &format!(
                    "region `{}` ends before it starts ({:#x}..{:#x})",
                    region.path, region.from, region.to
                ),
            ));
        }
    }
    for preset in &format.preset
    {
        let scope = AddScope {
            field_types: &field_types,
            current_field: None,
        };
        validate_when(format, preset.when.as_ref(), &scope, &format!("preset `{}`", preset.id))?;
    }
    validate_presets(format)?;
    return validate_transfers(format);
}

fn validate_path(format: &FormatSchema, path: &str) -> Result<(), AppError>
{
    if path.is_empty()
    {
        return Err(format_error(format, "a field has an empty path"));
    }
    return Ok(());
}

fn validate_location_ref(
    format: &FormatSchema,
    location: &LocationSchema,
    anchor_ids: &BTreeSet<&str>,
    context: &str,
) -> Result<(), AppError>
{
    if let LocationSchema::Anchored { anchor, .. } = location
    {
        if !anchor_ids.contains(anchor.as_str())
        {
            return Err(format_error(
                format,
                &format!("{context} references unknown anchor `{anchor}`"),
            ));
        }
    }
    return Ok(());
}

fn validate_checksum(
    format: &FormatSchema,
    checksum: &ChecksumSchema,
    anchor_ids: &BTreeSet<&str>,
) -> Result<(), AppError>
{
    validate_location_ref(format, &checksum.store.at, anchor_ids, "checksum store")?;
    let StoreType::U32 = checksum.store.kind;
    match checksum.algorithm
    {
        ChecksumAlgorithm::Crc32 =>
        {
            if checksum.polynomial.is_none()
                || checksum.reflected.is_none()
                || checksum.init.is_none()
                || checksum.xor_out.is_none()
            {
                return Err(format_error(
                    format,
                    "crc32 checksum needs polynomial, reflected, init and xor_out",
                ));
            }
        }
        ChecksumAlgorithm::Sum32 => {}
    }
    if let RangeEnd::Offset(to) = checksum.covers.to
    {
        if checksum.covers.from > to
        {
            return Err(format_error(
                format,
                &format!(
                    "checksum covers {:#x}..{:#x}, which ends before it starts",
                    checksum.covers.from, to
                ),
            ));
        }
    }
    return Ok(());
}

fn validate_scalar_shape(
    format: &FormatSchema,
    context: &str,
    shape: &ScalarShape<'_>,
) -> Result<ScalarWidth, AppError>
{
    if let Some(fixed) = shape.kind.fixed_width()
    {
        if shape.length.is_some()
        {
            return Err(format_error(
                format,
                &format!("{context}: `length` is not valid for a fixed-width type"),
            ));
        }
        return Ok(ScalarWidth(Some(fixed)));
    }
    match shape.kind
    {
        FieldType::Bits =>
        {
            return validate_bits_shape(format, context, shape);
        }
        FieldType::Bytes =>
        {
            let Some(length) = shape.length else
            {
                return Err(format_error(format, &format!("{context}: `bytes` needs `length`")));
            };
            if length == 0
            {
                return Err(format_error(
                    format,
                    &format!("{context}: `length` must not be zero"),
                ));
            }
            return Ok(ScalarWidth(Some(length)));
        }
        FieldType::Ascii | FieldType::Utf16le =>
        {
            if let Some(length) = shape.length
            {
                if length == 0
                {
                    return Err(format_error(
                        format,
                        &format!("{context}: `length` must not be zero"),
                    ));
                }
                if shape.kind == FieldType::Utf16le && length & 1 != 0
                {
                    return Err(format_error(
                        format,
                        &format!("{context}: `utf16le` length must be even"),
                    ));
                }
                return Ok(ScalarWidth(Some(length)));
            }
            return Ok(ScalarWidth(None));
        }
        _ =>
        {
            return Err(format_error(format, &format!("{context}: unsupported type")));
        }
    }
}

fn validate_bits_shape(
    format: &FormatSchema,
    context: &str,
    shape: &ScalarShape<'_>,
) -> Result<ScalarWidth, AppError>
{
    let length = shape.length.unwrap_or(1);
    if length == 0 || length > 8
    {
        return Err(format_error(
            format,
            &format!("{context}: `bits` length must be 1..=8 bytes"),
        ));
    }
    let total_bits = length
        .checked_mul(8)
        .ok_or_else(|| format_error(format, &format!("{context}: bit width overflows")))?;
    let offset = usize::from(shape.bit_offset.unwrap_or(0));
    if offset >= total_bits
    {
        return Err(format_error(
            format,
            &format!("{context}: `bit_offset` {offset} is outside {total_bits} bits"),
        ));
    }
    let count = match shape.bit_count
    {
        Some(count) => usize::from(count),
        None => total_bits
            .checked_sub(offset)
            .ok_or_else(|| format_error(format, &format!("{context}: bit range overflows")))?,
    };
    let end = offset
        .checked_add(count)
        .ok_or_else(|| format_error(format, &format!("{context}: bit range overflows")))?;
    if count == 0 || end > total_bits
    {
        return Err(format_error(
            format,
            &format!("{context}: bit range {offset}+{count} is outside {total_bits} bits"),
        ));
    }
    return Ok(ScalarWidth(Some(length)));
}

fn validate_field_common(
    format: &FormatSchema,
    context: &str,
    shape: &ScalarShape<'_>,
) -> Result<ScalarWidth, AppError>
{
    if shape.scale.is_some() && !shape.kind.is_numeric()
    {
        return Err(format_error(
            format,
            &format!("{context}: `scale` is only valid for numeric types"),
        ));
    }
    if shape.kind != FieldType::Bits && (shape.bit_offset.is_some() || shape.bit_count.is_some())
    {
        return Err(format_error(
            format,
            &format!("{context}: `bit_offset` and `bit_count` are only valid for `bits`"),
        ));
    }
    if let Some(edit) = shape.edit
    {
        // Offsets count in the decoded bytes.
        if format.decode.is_some() && format.encode.is_none()
        {
            return Err(format_error(
                format,
                &format!("{context}: a format with `decode` takes `edit` only when it has `encode` too"),
            ));
        }
        let has_bounds = edit.min.is_some() || edit.max.is_some();
        if has_bounds != edit.one_of.is_empty()
        {
            return Err(format_error(
                format,
                &format!("{context}: `edit` needs `min`, `max` or both, or `one_of` in place of them"),
            ));
        }
        if let (Some(min), Some(max)) = (&edit.min, &edit.max)
        {
            if min.as_f64() > max.as_f64()
            {
                return Err(format_error(
                    format,
                    &format!("{context}: `edit.min` is greater than `edit.max`"),
                ));
            }
        }
    }
    return validate_scalar_shape(format, context, shape);
}

fn field_shape(field: &FieldSchema) -> ScalarShape<'_>
{
    return ScalarShape {
        kind: field.kind,
        scale: field.scale.as_ref(),
        edit: field.edit.as_ref(),
        length: field.length,
        bit_offset: field.bit_offset,
        bit_count: field.bit_count,
    };
}

fn validate_element(
    format: &FormatSchema,
    array: &ArraySchema,
) -> Result<Option<usize>, AppError>
{
    let element = &array.element;
    if let Some(fields) = &element.fields
    {
        validate_struct_element_flags(format, array, element)?;
        if fields.is_empty()
        {
            return Err(format_error(
                format,
                &format!("array `{}`: element `fields` must not be empty", array.path),
            ));
        }
        return validate_struct_element_fields(format, array, fields).map(Some);
    }
    let Some(kind) = element.kind else
    {
        return Err(format_error(
            format,
            &format!("array `{}`: element needs `type` or `fields`", array.path),
        ));
    };
    let context = format!("array `{}` element", array.path);
    let shape = ScalarShape {
        kind,
        scale: element.scale.as_ref(),
        edit: element.edit.as_ref(),
        length: element.length,
        bit_offset: element.bit_offset,
        bit_count: element.bit_count,
    };
    let width = validate_field_common(format, &context, &shape)?;
    return Ok(width.0);
}

/// The elements of an array are edited in every save that has the array.
fn refuse_edit_when(format: &FormatSchema, edit: Option<&EditSchema>, context: &str) -> Result<(), AppError>
{
    if edit.is_some_and(|edit| return edit.when.is_some())
    {
        return Err(format_error(format, &format!("{context}: `edit` takes `when` only outside of an array")));
    }
    return Ok(());
}

fn validate_struct_element_flags(
    format: &FormatSchema,
    array: &ArraySchema,
    element: &ElementSchema,
) -> Result<(), AppError>
{
    let has_scalar = element.kind.is_some()
        || element.scale.is_some()
        || element.unit.is_some()
        || element.category.is_some()
        || element.description.is_some()
        || element.confidence.is_some()
        || element.source.is_some()
        || element.edit.is_some()
        || element.in_file_name
        || element.length.is_some()
        || element.bit_offset.is_some()
        || element.bit_count.is_some();
    if has_scalar
    {
        return Err(format_error(
            format,
            &format!(
                "array `{}`: an element with `fields` cannot also declare scalar attributes",
                array.path
            ),
        ));
    }
    return Ok(());
}

fn validate_struct_element_fields(
    format: &FormatSchema,
    array: &ArraySchema,
    fields: &[FieldSchema],
) -> Result<usize, AppError>
{
    let mut paths = BTreeSet::new();
    let mut spans: Vec<ElementSpan<'_>> = Vec::new();
    let mut max_end = 0usize;
    for field in fields
    {
        let context = format!("array `{}` element field `{}`", array.path, field.path);
        validate_path(format, &field.path)?;
        if !paths.insert(field.path.as_str())
        {
            return Err(format_error(
                format,
                &format!("{context}: duplicate element field path"),
            ));
        }
        if field.when.is_some()
        {
            return Err(format_error(
                format,
                &format!("{context}: `when` belongs to the whole array"),
            ));
        }
        refuse_edit_when(format, field.edit.as_ref(), &context)?;
        let LocationSchema::Absolute(offset) = field.at else
        {
            return Err(format_error(
                format,
                &format!("{context}: element fields need an absolute byte offset"),
            ));
        };
        let width = validate_field_common(format, &context, &field_shape(field))?;
        let Some(width) = width.0 else
        {
            return Err(format_error(
                format,
                &format!("{context}: element fields need a fixed `length`"),
            ));
        };
        let end = offset
            .checked_add(width)
            .ok_or_else(|| format_error(format, &format!("{context}: byte range overflows")))?;
        spans.push(ElementSpan {
            path: &field.path,
            from: offset,
            to: end,
            bits: bit_mask(format.endian, field, width),
        });
        max_end = max_end.max(end);
    }
    validate_element_overlaps(format, array, &spans)?;
    if let Some(stride) = array.stride
    {
        if stride == 0
        {
            return Err(format_error(
                format,
                &format!("array `{}`: `stride` must not be zero", array.path),
            ));
        }
        if stride < max_end
        {
            return Err(format_error(
                format,
                &format!(
                    "array `{}`: stride {stride} is smaller than the element size {max_end}",
                    array.path
                ),
            ));
        }
    }
    return Ok(max_end);
}

fn validate_array(
    format: &FormatSchema,
    array: &ArraySchema,
    anchor_ids: &BTreeSet<&str>,
    field_types: &BTreeMap<&str, (usize, FieldType)>,
) -> Result<(), AppError>
{
    if array.path.is_empty()
    {
        return Err(format_error(format, "an array has an empty path"));
    }
    match &array.count
    {
        CountSchema::Fixed(_) => {}
        CountSchema::UntilNext { .. } =>
        {
            if !matches!(array.at, LocationSchema::Anchored { .. })
            {
                return Err(format_error(
                    format,
                    &format!(
                        "array `{}`: `until_next` count needs an anchored array location",
                        array.path
                    ),
                ));
            }
        }
        CountSchema::Field { field, .. } =>
        {
            if field.is_empty()
            {
                return Err(format_error(
                    format,
                    &format!("array `{}`: count field path is empty", array.path),
                ));
            }
        }
    }
    let context = format!("array `{}`", array.path);
    validate_location_ref(format, &array.at, anchor_ids, &context)?;
    let scope = AddScope {
        field_types,
        current_field: None,
    };
    validate_location_add(format, &array.at, &scope, &context)?;
    validate_when(format, array.when.as_ref(), &scope, &context)?;
    refuse_edit_when(format, array.element.edit.as_ref(), &context)?;
    if array.packed
    {
        validate_packed(format, array)?;
    }
    let element_width = validate_element(format, array)?;
    if let Some(stride) = array.stride
    {
        if stride == 0
        {
            return Err(format_error(
                format,
                &format!("array `{}`: `stride` must not be zero", array.path),
            ));
        }
        if element_width.is_some_and(|width| stride < width)
        {
            return Err(format_error(
                format,
                &format!(
                    "array `{}`: stride {stride} is smaller than the element size",
                    array.path
                ),
            ));
        }
    }
    if array.stride.is_none() && element_width.is_none()
    {
        return Err(format_error(
            format,
            &format!(
                "array `{}`: `stride` is required when the element has no fixed width",
                array.path
            ),
        ));
    }
    return Ok(());
}
