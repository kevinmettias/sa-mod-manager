//! The rule that no two fields of one array element read the same bit.

use crate::capabilities::save_layout::annotated::{Endian, FieldType};
use crate::capabilities::save_layout::schema::{ArraySchema, FieldSchema, FormatSchema};
use crate::prelude::*;
use super::format_error;

/// The part of one array element that a field reads.
pub(super) struct ElementSpan<'a>
{
    pub(super) path: &'a str,
    pub(super) from: usize,
    pub(super) to: usize,
    /// For a `bits` field, which bits of each byte it reads, first byte first.
    pub(super) bits: Option<Vec<u8>>,
}

impl ElementSpan<'_>
{
    /// The bits of the element's byte `at` that the field reads.
    fn mask_at(&self, at: usize) -> u8
    {
        let Some(index) = at.checked_sub(self.from).filter(|_| return at < self.to) else
        {
            return 0;
        };
        return match &self.bits
        {
            Some(bits) => bits.get(index).copied().unwrap_or(0),
            None => u8::MAX,
        };
    }

    /// Whether both fields read a common bit.
    fn overlaps(&self, other: &ElementSpan<'_>) -> bool
    {
        let mut shared = self.from.max(other.from)..self.to.min(other.to);
        return shared.any(|at| return self.mask_at(at) & other.mask_at(at) != 0);
    }
}

/// Which bits of its bytes a `bits` field reads. Bit 0 is the lowest bit of
/// the number the bytes hold, so the byte order decides where it lies.
pub(super) fn bit_mask(endian: Endian, field: &FieldSchema, width: usize) -> Option<Vec<u8>>
{
    if field.kind != FieldType::Bits
    {
        return None;
    }
    let first = usize::from(field.bit_offset.unwrap_or(0));
    let end = field
        .bit_count
        .map_or(width.saturating_mul(8), |count| return first.saturating_add(usize::from(count)));
    let mut mask: Vec<u8> = (0..width)
        .map(|byte| {
            return (0..8usize)
                .filter(|bit| return (first..end).contains(&byte.saturating_mul(8).saturating_add(*bit)))
                .fold(0u8, |bits, bit| return bits | 1u8 << bit);
        })
        .collect();
    if endian == Endian::Big
    {
        mask.reverse();
    }
    return Some(mask);
}

/// Two fields of one element may not read the same bit. Two `bits` fields may
/// share a byte, as a record's flags do.
pub(super) fn validate_element_overlaps(
    format: &FormatSchema,
    array: &ArraySchema,
    spans: &[ElementSpan<'_>],
) -> Result<(), AppError>
{
    for (position, left) in spans.iter().enumerate()
    {
        for right in spans.iter().skip(position.saturating_add(1))
        {
            if left.overlaps(right)
            {
                return Err(format_error(
                    format,
                    &format!(
                        "array `{}`: fields `{}` and `{}` overlap inside one element",
                        array.path, left.path, right.path
                    ),
                ));
            }
        }
    }
    return Ok(());
}
