//! Shared building blocks for the per-block named field families.
//!
//! Each family module matches one block (or a group of related blocks), looks
//! up its documented field table and builds a bounds-safe [`ResolvedField`]
//! relative to the block payload. Count-indexed arrays check the index against
//! the count the save stores (or the fixed capacity when every slot exists).

use crate::prelude::*;

use super::address::{FieldKind, ResolvedField};
use super::layout::{SaSaveFile, read_u16, read_u32};

/// The error for an address no family recognizes.
pub(crate) fn unknown_address(address: &str) -> AppError
{
    return AppError::Usage(format!("unknown save address `{address}`"));
}

/// Parse the numeric index at `position` in a split address.
pub(crate) fn address_index(parts: &[&str], position: usize) -> Result<usize, AppError>
{
    let value = parts.get(position).ok_or_else(|| unknown_address(""))?;
    return value
        .parse::<usize>()
        .map_err(|_| AppError::Usage(format!("`{value}` is not an index in a save address")));
}

/// Build a resolved field inside `block` at a payload-relative offset.
pub(crate) fn field(
    save: &SaSaveFile,
    address: &str,
    block: usize,
    offset: usize,
    kind: FieldKind,
    text_len: usize,
) -> Result<ResolvedField, AppError>
{
    let base = save
        .blocks
        .get(block)
        .map(|entry| entry.payload_offset)
        .ok_or_else(|| AppError::Usage(format!("the save has no block {block}")))?;
    let offset = base.checked_add(offset).ok_or_else(|| {
        AppError::Usage(format!("address `{address}` overflows the save offset"))
    })?;
    return Ok(ResolvedField {
        address: address.to_string(),
        block,
        offset,
        kind,
        text_len,
    });
}

/// Find a `(name, payload offset, kind)` leaf in a field table.
pub(crate) fn lookup(table: &[(&str, usize, FieldKind)], name: &str) -> Option<(usize, FieldKind)>
{
    return table
        .iter()
        .find(|(candidate, _, _)| *candidate == name)
        .map(|(_, offset, kind)| (*offset, *kind));
}

/// Resolve a leaf from a field table inside a count-indexed array.
pub(crate) fn resolve_table_field(
    save: &SaSaveFile,
    address: &str,
    block: usize,
    base: usize,
    table: &[(&str, usize, FieldKind)],
    name: &str,
) -> Result<ResolvedField, AppError>
{
    let Some((offset, kind)) = lookup(table, name) else {
        return Err(unknown_address(address));
    };
    let text_len = if kind == FieldKind::Text { 8 } else { 0 };
    return field(save, address, block, base.saturating_add(offset), kind, text_len);
}

/// Bounds-check `index` and compute its payload-relative base offset.
pub(crate) fn array_base(
    save: &SaSaveFile,
    block: usize,
    index: usize,
    count: usize,
    stride: usize,
    header: usize,
) -> Option<usize>
{
    if index >= count
    {
        return None;
    }
    let base = index.checked_mul(stride)?.checked_add(header)?;
    let payload_len = save.payload(block).len();
    if base >= payload_len
    {
        return None;
    }
    return Some(base);
}

/// A `u32` stored at `offset` in the block payload, widened to `usize`.
pub(crate) fn payload_u32(save: &SaSaveFile, block: usize, offset: usize) -> usize
{
    return usize::try_from(read_u32(save.payload(block), offset).unwrap_or_default())
        .unwrap_or_default();
}

/// A `u16` stored at `offset` in the block payload, widened to `usize`.
pub(crate) fn payload_u16(save: &SaSaveFile, block: usize, offset: usize) -> usize
{
    return usize::from(read_u16(save.payload(block), offset).unwrap_or_default());
}
