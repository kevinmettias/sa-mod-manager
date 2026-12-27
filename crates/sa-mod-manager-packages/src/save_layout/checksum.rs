//! The checksum family: `crc32` and `sum32`, verified on read and recomputed
//! on write.

use crate::prelude::*;
use super::annotated::{AnnotatedChecksum, ByteRange, Endian};
use super::context::{LayoutContext, format_error};
use super::schema::{
    ChecksumAlgorithm, ChecksumSchema, FormatSchema, RangeEnd,
};

fn require_checksum(format: &FormatSchema) -> Result<&ChecksumSchema, AppError>
{
    let Some(checksum) = &format.checksum else
    {
        return Err(format_error(&format.id, "the format declares no checksum"));
    };
    return Ok(checksum);
}

fn resolve_store_offset(
    layout: &LayoutContext<'_>,
    checksum: &ChecksumSchema,
) -> Result<usize, AppError>
{
    let store = layout.resolve(&checksum.store.at, "checksum store", None)?;
    let end = store.checked_add(4).ok_or_else(|| {
        format_error(&layout.format.id, "checksum store offset overflows")
    })?;
    if end > layout.logical_len
    {
        return Err(format_error(
            &layout.format.id,
            &format!(
                "checksum store at {store:#x}..{end:#x} lies past the {:#x}-byte save",
                layout.logical_len
            ),
        ));
    }
    return Ok(store);
}

fn covered_end(
    layout: &LayoutContext<'_>,
    checksum: &ChecksumSchema,
    store_offset: usize,
) -> usize
{
    return match checksum.covers.to
    {
        RangeEnd::Offset(offset) => offset,
        RangeEnd::FileEnd => layout.bytes.len(),
        RangeEnd::StructEnd => layout.logical_len,
        RangeEnd::Store => store_offset,
    };
}

fn compute_value(
    layout: &LayoutContext<'_>,
    checksum: &ChecksumSchema,
    store_offset: usize,
) -> Result<(usize, usize, u32), AppError>
{
    let from = checksum.covers.from;
    let to = covered_end(layout, checksum, store_offset);
    if from > to
    {
        return Err(format_error(
            &layout.format.id,
            &format!("checksum covers {from:#x}..{to:#x}, which ends before it starts"),
        ));
    }
    let limit = layout.logical_len.max(layout.bytes.len());
    if to > limit
    {
        return Err(format_error(
            &layout.format.id,
            &format!("checksum range ends at {to:#x}, past the {limit:#x}-byte save"),
        ));
    }
    let value = match checksum.algorithm
    {
        ChecksumAlgorithm::Sum32 => sum32_checksum(layout, from, to),
        ChecksumAlgorithm::Crc32 => crc32_checksum(layout, checksum, from, to)?,
    };
    return Ok((from, to, value));
}

fn sum32_checksum(layout: &LayoutContext<'_>, from: usize, to: usize) -> u32
{
    let mut sum = 0u32;
    for index in from..to
    {
        sum = sum.wrapping_add(u32::from(layout.padded_byte(index)));
    }
    return sum;
}

fn crc32_checksum(
    layout: &LayoutContext<'_>,
    checksum: &ChecksumSchema,
    from: usize,
    to: usize,
) -> Result<u32, AppError>
{
    let Some(polynomial) = checksum.polynomial else
    {
        return Err(format_error(&layout.format.id, "crc32 checksum needs `polynomial`"));
    };
    let reflected = checksum.reflected.unwrap_or(true);
    let init = checksum.init.unwrap_or(0);
    let xor_out = checksum.xor_out.unwrap_or(0);
    let mut crc = init;
    if reflected
    {
        for index in from..to
        {
            crc = crc32_reflected_step(crc, layout.padded_byte(index), polynomial);
        }
    }
    else
    {
        for index in from..to
        {
            crc = crc32_direct_step(crc, layout.padded_byte(index), polynomial);
        }
    }
    return Ok(crc ^ xor_out);
}

fn crc32_reflected_step(mut crc: u32, byte: u8, polynomial: u32) -> u32
{
    crc ^= u32::from(byte);
    for _ in 0..8
    {
        if crc & 1 != 0
        {
            crc = crc.wrapping_shr(1) ^ polynomial;
        }
        else
        {
            crc = crc.wrapping_shr(1);
        }
    }
    return crc;
}

fn crc32_direct_step(mut crc: u32, byte: u8, polynomial: u32) -> u32
{
    crc ^= u32::from(byte).wrapping_shl(24);
    for _ in 0..8
    {
        if crc & 0x8000_0000 != 0
        {
            crc = crc.wrapping_shl(1) ^ polynomial;
        }
        else
        {
            crc = crc.wrapping_shl(1);
        }
    }
    return crc;
}

fn read_stored(layout: &LayoutContext<'_>, store_offset: usize, endian: Endian) -> u32
{
    let bytes = [
        layout.padded_byte(store_offset),
        layout.padded_byte(store_offset.saturating_add(1)),
        layout.padded_byte(store_offset.saturating_add(2)),
        layout.padded_byte(store_offset.saturating_add(3)),
    ];
    return match endian
    {
        Endian::Little => u32::from_le_bytes(bytes),
        Endian::Big => u32::from_be_bytes(bytes),
    };
}

/// Verify a format's checksum over its save bytes and record both values.
pub(super) fn verify_checksum(layout: &LayoutContext<'_>) -> Result<AnnotatedChecksum, AppError>
{
    let checksum = require_checksum(layout.format)?;
    let store_offset = resolve_store_offset(layout, checksum)?;
    let (from, to, recomputed) = compute_value(layout, checksum, store_offset)?;
    let stored = read_stored(layout, store_offset, layout.format.endian);
    return Ok(AnnotatedChecksum {
        algorithm: checksum.algorithm.name().to_string(),
        covers: ByteRange { from, to },
        store: ByteRange {
            from: store_offset,
            to: store_offset.saturating_add(4),
        },
        stored,
        recomputed,
        verified: stored == recomputed && !is_blank(layout, from..to),
    });
}

/// Whether there is nothing but zeros where the save should be, as a crash
/// while saving can leave it. Their checksum is right in some families.
fn is_blank(layout: &LayoutContext<'_>, mut covered: std::ops::Range<usize>) -> bool
{
    return covered.all(|offset| return layout.padded_byte(offset) == 0);
}

/// Recompute a format's checksum over `bytes` and write it into its store.
pub(super) fn write_checksum(format: &FormatSchema, bytes: &mut [u8]) -> Result<u32, AppError>
{
    let checksum = require_checksum(format)?;
    let (store_offset, recomputed) = {
        let layout = LayoutContext::new(format, bytes)?;
        let store_offset = resolve_store_offset(&layout, checksum)?;
        let (_, _, recomputed) = compute_value(&layout, checksum, store_offset)?;
        (store_offset, recomputed)
    };
    let end = store_offset
        .checked_add(4)
        .ok_or_else(|| format_error(&format.id, "checksum store offset overflows"))?;
    if end > bytes.len()
    {
        return Err(format_error(
            &format.id,
            &format!(
                "checksum store at {store_offset:#x}..{end:#x} is past the end of the {:#x}-byte file",
                bytes.len()
            ),
        ));
    }
    let encoded = match format.endian
    {
        Endian::Little => recomputed.to_le_bytes(),
        Endian::Big => recomputed.to_be_bytes(),
    };
    let Some(slot) = bytes.get_mut(store_offset..end) else
    {
        return Err(format_error(&format.id, "checksum store lies outside the file"));
    };
    slot.copy_from_slice(&encoded);
    return Ok(recomputed);
}
