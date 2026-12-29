//! The save-layout interpreter: turns one save's bytes into the annotated
//! layout (fields, arrays, regions, checksum and unmapped ranges).

use crate::prelude::*;
use super::annotated::{
    AnnotatedArray, AnnotatedField, AnnotatedLayout, AnnotatedRegion, ByteRange, FieldType,
};
use super::checksum;
use super::context::{LayoutContext, format_error};
use super::decode::{
    DecodedScalar, ValueAttributes, attributes_from_element, attributes_from_field, decode_scalar,
};
use super::packed_bits::PackedBits;
use super::schema::{ArraySchema, CountSchema, FieldSchema, FormatSchema, LocationSchema};

struct Interpretation
{
    fields: Vec<AnnotatedField>,
    arrays: Vec<AnnotatedArray>,
    integers: BTreeMap<String, i64>,
}

impl Interpretation
{
    fn record(&mut self, path: String, decoded: DecodedScalar)
    {
        if let Some(integer) = decoded.integer
        {
            self.integers.insert(path, integer);
        }
        self.fields.push(decoded.field);
    }
}

pub(super) fn interpret_layout(format: &FormatSchema, bytes: &[u8]) -> Result<AnnotatedLayout, AppError>
{
    let layout = LayoutContext::new(format, bytes)?;
    let mut output = Interpretation {
        fields: Vec::new(),
        arrays: Vec::new(),
        integers: BTreeMap::new(),
    };
    for field in &format.field
    {
        if !layout.has_part_of(&field.at) || field.when.as_ref().is_some_and(|when| return !when.holds(&output.integers))
        {
            continue;
        }
        let context = format!("field `{}`", field.path);
        let offset = layout.resolve(&field.at, &context, Some(&output.integers))?;
        let mut attributes = attributes_from_field(field);
        let asks_for = field.edit.as_ref().and_then(|edit| return edit.when.as_ref());
        if let Some(when) = asks_for.filter(|when| return !when.holds(&output.integers))
        {
            attributes.close_edit(&when.field);
        }
        let decoded = decode_scalar(&layout, &field.path, offset, &attributes)?;
        if let Some(integer) = decoded.integer
        {
            output.integers.insert(field.path.clone(), integer);
        }
        output.fields.push(decoded.field);
    }
    for array in &format.array
    {
        if !layout.has_part_of(&array.at) || array.when.as_ref().is_some_and(|when| return !when.holds(&output.integers))
        {
            continue;
        }
        interpret_array(&layout, array, &mut output)?;
    }
    let mut regions = Vec::new();
    for region in &format.region
    {
        if region.to > layout.logical_len
        {
            return Err(format_error(
                &format.id,
                &format!(
                    "region `{}` ends at {:#x}, past the {:#x}-byte save, so it was cut off or is damaged",
                    region.path, region.to, layout.logical_len
                ),
            ));
        }
        regions.push(AnnotatedRegion {
            path: region.path.clone(),
            from: region.from,
            to: region.to,
            category: region.category.clone().unwrap_or_default(),
            description: region.description.clone().unwrap_or_default(),
            source: region.source.clone().unwrap_or_default(),
        });
    }
    let checksum_report = match &format.checksum
    {
        Some(_) => Some(checksum::verify_checksum(&layout)?),
        None => None,
    };
    let unmapped_ranges = compute_unmapped_ranges(
        &layout,
        &output.fields,
        &regions,
        checksum_report.as_ref(),
    );
    let is_not_whole = !is_whole(format, &output, bytes.len());
    return Ok(AnnotatedLayout {
        format: format.id.clone(),
        endian: format.endian,
        file_size: bytes.len(),
        struct_size: format.struct_size,
        package: None,
        anchors: layout.anchors.listed,
        fields: output.fields,
        arrays: output.arrays,
        regions,
        checksum: checksum_report,
        unmapped_ranges,
        lists_every_field: format.route,
        written_along: format.written_along.clone(),
        is_not_whole,
    });
}

/// Whether the save agrees with what it says of itself. A field that is not in the
/// file agrees with nothing: the end of a save that was cut off holds its sum.
fn is_whole(format: &FormatSchema, output: &Interpretation, length: usize) -> bool
{
    let value_of = |path: &str| return output.fields.iter().find(|field| return field.path == path).map(|field| return &field.value);
    let sums_agree = format
        .whole_when_same
        .as_ref()
        .is_none_or(|[left, right]| return value_of(left).is_some_and(|value| return Some(value) == value_of(right)));
    let is_as_long = format
        .size_in
        .as_ref()
        .is_none_or(|path| return output.integers.get(path).and_then(|size| return usize::try_from(*size).ok()) == Some(length));
    return sums_agree && is_as_long;
}

fn interpret_array(
    layout: &LayoutContext<'_>,
    array: &ArraySchema,
    output: &mut Interpretation,
) -> Result<(), AppError>
{
    let context = format!("array `{}`", array.path);
    let base = layout.resolve(&array.at, &context, Some(&output.integers))?;
    let count = resolve_count(layout, array, base, &output.integers)?;
    let packed = PackedBits::of(array);
    let (stride, struct_fields) = if packed.is_some() { (0, None) } else { element_layout(layout, array)? };
    if count > 0
    {
        let span = packed.map_or_else(|| return count.checked_mul(stride), |packed| return packed.bytes_for(count));
        let total = span
            .and_then(|span| base.checked_add(span))
            .ok_or_else(|| format_error(&layout.format.id, &format!("{context}: array extent overflows")))?;
        if total > layout.logical_len
        {
            return Err(format_error(
                &layout.format.id,
                &format!(
                    "{context}: {count} element(s) at {base:#x}, up to {total:#x}, run past the {:#x}-byte save, so it was cut off or is damaged",
                    layout.logical_len
                ),
            ));
        }
    }
    output.arrays.push(AnnotatedArray {
        path: array.path.clone(),
        offset: base,
        count,
        stride,
    });
    let placement = ArrayResolved {
        layout,
        array,
        base,
        count,
        stride,
        packed,
    };
    if let Some(struct_fields) = struct_fields
    {
        return placement.interpret_struct(struct_fields, output);
    }
    let Some(kind) = array.element.kind else
    {
        return Err(format_error(
            &layout.format.id,
            &format!("{context}: element has neither `type` nor `fields`"),
        ));
    };
    let attributes = attributes_from_element(&array.element, kind);
    return placement.interpret_scalar(&attributes, output);
}

struct ArrayResolved<'a>
{
    layout: &'a LayoutContext<'a>,
    array: &'a ArraySchema,
    base: usize,
    count: usize,
    stride: usize,
    packed: Option<PackedBits>,
}

impl ArrayResolved<'_>
{
    /// Where an element of a packed array lies: its byte, and its lowest bit there.
    fn packed_place(&self, packed: PackedBits, index: usize, context: &str) -> Result<(usize, u8), AppError>
    {
        return packed
            .place(index)
            .and_then(|(byte, bit)| return Some((self.base.checked_add(byte)?, bit)))
            .ok_or_else(|| format_error(&self.layout.format.id, &format!("{context}: element offset overflows")));
    }

    fn element_offset(&self, index: usize, context: &str) -> Result<usize, AppError>
    {
        return index
            .checked_mul(self.stride)
            .and_then(|step| self.base.checked_add(step))
            .ok_or_else(|| format_error(&self.layout.format.id, &format!("{context}: element offset overflows")));
    }

    fn interpret_struct(
        &self,
        struct_fields: &[FieldSchema],
        output: &mut Interpretation,
    ) -> Result<(), AppError>
    {
        let context = format!("array `{}`", self.array.path);
        for index in 0..self.count
        {
            let element_base = self.element_offset(index, &context)?;
            for field in struct_fields
            {
                let LocationSchema::Absolute(relative) = &field.at else
                {
                    return Err(format_error(
                        &self.layout.format.id,
                        &format!("{context}: element field `{}` needs an absolute offset", field.path),
                    ));
                };
                let offset = element_base.checked_add(*relative).ok_or_else(|| {
                    format_error(&self.layout.format.id, &format!("{context}: element field offset overflows"))
                })?;
                let path = format!("{}[{index}].{}", self.array.path, field.path);
                let attributes = attributes_from_field(field);
                let decoded = decode_scalar(self.layout, &path, offset, &attributes)?;
                output.record(path, decoded);
            }
        }
        return Ok(());
    }

    fn interpret_scalar(
        &self,
        attributes: &ValueAttributes,
        output: &mut Interpretation,
    ) -> Result<(), AppError>
    {
        let context = format!("array `{}`", self.array.path);
        for index in 0..self.count
        {
            let path = format!("{}[{index}]", self.array.path);
            let decoded = if let Some(packed) = self.packed
            {
                let (offset, bit) = self.packed_place(packed, index, &context)?;
                decode_scalar(self.layout, &path, offset, &attributes.at_bits(bit, packed.each()))?
            }
            else
            {
                decode_scalar(self.layout, &path, self.element_offset(index, &context)?, attributes)?
            };
            output.record(path, decoded);
        }
        return Ok(());
    }
}

fn resolve_count(
    layout: &LayoutContext<'_>,
    array: &ArraySchema,
    base: usize,
    integers: &BTreeMap<String, i64>,
) -> Result<usize, AppError>
{
    return match &array.count
    {
        CountSchema::Fixed(count) => Ok(*count),
        CountSchema::Field { field, divisor } =>
        {
            let Some(value) = integers.get(field).copied() else
            {
                return Err(format_error(
                    &layout.format.id,
                    &format!(
                        "array `{}`: count field `{field}` was not resolved to an integer",
                        array.path
                    ),
                ));
            };
            if value < 0
            {
                return Err(format_error(
                    &layout.format.id,
                    &format!("array `{}`: count field `{field}` is negative ({value})", array.path),
                ));
            }
            let value = usize::try_from(value).map_err(|_| {
                format_error(
                    &layout.format.id,
                    &format!("array `{}`: count field `{field}` is too large", array.path),
                )
            })?;
            return value.checked_div(*divisor).ok_or_else(|| {
                format_error(
                    &layout.format.id,
                    &format!("array `{}`: count field `{field}` divisor is zero", array.path),
                )
            });
        }
        CountSchema::UntilNext { trailing, divisor } =>
        {
            let LocationSchema::Anchored { anchor, index, .. } = &array.at else
            {
                return Err(format_error(
                    &layout.format.id,
                    &format!(
                        "array `{}`: `until_next` count needs an anchored array location",
                        array.path
                    ),
                ));
            };
            let context = format!("array `{}`", array.path);
            let end = layout.span_end(anchor, *index, &context)?;
            let span = end.saturating_sub(base).saturating_sub(*trailing);
            return span.checked_div(*divisor).ok_or_else(|| {
                format_error(
                    &layout.format.id,
                    &format!("array `{}`: `until_next` divisor is zero", array.path),
                )
            });
        }
    };
}

fn element_layout<'a>(
    layout: &LayoutContext<'_>,
    array: &'a ArraySchema,
) -> Result<(usize, Option<&'a [FieldSchema]>), AppError>
{
    let element = &array.element;
    if let Some(fields) = &element.fields
    {
        let mut max_end = 0usize;
        for field in fields
        {
            let LocationSchema::Absolute(offset) = &field.at else
            {
                return Err(format_error(
                    &layout.format.id,
                    &format!("array `{}`: element field `{}` needs an absolute offset", array.path, field.path),
                ));
            };
            let width = fixed_scalar_width(field.kind, field.length).ok_or_else(|| {
                format_error(
                    &layout.format.id,
                    &format!("array `{}`: element field `{}` needs a fixed width", array.path, field.path),
                )
            })?;
            let end = offset
                .checked_add(width)
                .ok_or_else(|| format_error(&layout.format.id, &format!("array `{}`: element range overflows", array.path)))?;
            max_end = max_end.max(end);
        }
        let stride = array.stride.unwrap_or(max_end);
        return Ok((stride, Some(fields.as_slice())));
    }
    let Some(kind) = element.kind else
    {
        return Err(format_error(
            &layout.format.id,
            &format!("array `{}`: element has neither `type` nor `fields`", array.path),
        ));
    };
    let width = fixed_scalar_width(kind, element.length);
    let Some(stride) = array.stride.or(width) else
    {
        return Err(format_error(
            &layout.format.id,
            &format!("array `{}`: stride is required for this element type", array.path),
        ));
    };
    return Ok((stride, None));
}

fn fixed_scalar_width(kind: FieldType, length: Option<usize>) -> Option<usize>
{
    if let Some(fixed) = kind.fixed_width()
    {
        return Some(fixed);
    }
    return match kind
    {
        FieldType::Bits => Some(length.unwrap_or(1)),
        FieldType::Bytes | FieldType::Ascii | FieldType::Utf16le => length,
        _ => None,
    };
}

fn compute_unmapped_ranges(
    layout: &LayoutContext<'_>,
    fields: &[AnnotatedField],
    regions: &[AnnotatedRegion],
    checksum: Option<&super::annotated::AnnotatedChecksum>,
) -> Vec<ByteRange>
{
    let mut mapped: Vec<(usize, usize)> = Vec::new();
    for field in fields
    {
        mapped.push((field.offset, field.offset.saturating_add(field.length)));
    }
    for region in regions
    {
        mapped.push((region.from, region.to));
    }
    if let Some(checksum) = checksum
    {
        mapped.push((checksum.store.from, checksum.store.to));
    }
    mapped.retain(|(from, to)| from < to);
    mapped.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.cmp(&right.1)));
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (from, to) in mapped
    {
        if let Some(last) = merged.last_mut()
        {
            if from <= last.1
            {
                last.1 = last.1.max(to);
                continue;
            }
        }
        merged.push((from, to));
    }
    let mut ranges = Vec::new();
    let mut cursor = 0usize;
    for (from, to) in merged
    {
        if from > cursor
        {
            ranges.push(ByteRange { from: cursor, to: from.min(layout.logical_len) });
        }
        if to > cursor
        {
            cursor = to;
        }
    }
    if cursor < layout.logical_len
    {
        ranges.push(ByteRange {
            from: cursor,
            to: layout.logical_len,
        });
    }
    ranges.retain(|range| range.from < range.to);
    return ranges;
}
