//! The marker block: radar and map markers.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, array_base, resolve_table_field,
};
use super::{SaSaveFile, AppError};

pub(super) const MARKER_BLOCK: usize = 27;

pub(super) const MARKER_BYTES: usize = 0x1C;

pub(super) const MARKER_CAPACITY: usize = 5;

pub(super) const MARKER_FIELDS: [(&str, usize, FieldKind); 7] = [
    ("exists", 0x00, FieldKind::U32),
    ("x", 0x04, FieldKind::F32),
    ("y", 0x08, FieldKind::F32),
    ("z", 0x0C, FieldKind::F32),
    ("color_r", 0x10, FieldKind::U32),
    ("color_g", 0x14, FieldKind::U32),
    ("color_b", 0x18, FieldKind::U32),
];

pub(super) fn resolve_marker(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    let index = address_index(parts, 1)?;
    let Some(base) = array_base(save, MARKER_BLOCK, index, MARKER_CAPACITY, MARKER_BYTES, 0)
    else {
        return Err(AppError::Usage(format!(
            "marker {index} does not exist; block 27 holds {MARKER_CAPACITY}"
        )));
    };
    let name = parts.get(2).copied().unwrap_or("");
    return resolve_table_field(save, address, MARKER_BLOCK, base, &MARKER_FIELDS, name);
}
