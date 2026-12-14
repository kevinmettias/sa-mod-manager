//! The path block's addressable fields.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, array_base, field, resolve_table_field,
};
use super::{SaSaveFile, AppError};

pub(super) const PATH_BLOCK: usize = 5;

pub(super) const PATH_HEADER: usize = 4;

pub(super) const PATH_BYTES: usize = 0x1C;

pub(super) const PATH_FIELDS: [(&str, usize, FieldKind); 7] = [
    ("x1", 0x00, FieldKind::F32),
    ("x2", 0x04, FieldKind::F32),
    ("y1", 0x08, FieldKind::F32),
    ("y2", 0x0C, FieldKind::F32),
    ("z1", 0x10, FieldKind::F32),
    ("z2", 0x14, FieldKind::F32),
    ("flags", 0x18, FieldKind::U32),
];

pub(super) fn resolve_path(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    if parts.get(1).copied() == Some("count")
    {
        return field(save, address, PATH_BLOCK, 0, FieldKind::U32, 0);
    }
    let index = address_index(parts, 1)?;
    let capacity = save
        .payload(PATH_BLOCK)
        .len()
        .saturating_sub(PATH_HEADER)
        / PATH_BYTES;
    let Some(base) = array_base(save, PATH_BLOCK, index, capacity, PATH_BYTES, PATH_HEADER) else {
        return Err(AppError::Usage(format!(
            "path {index} does not exist; the save holds {capacity}"
        )));
    };
    let name = parts.get(2).copied().unwrap_or("");
    return resolve_table_field(save, address, PATH_BLOCK, base, &PATH_FIELDS, name);
}
