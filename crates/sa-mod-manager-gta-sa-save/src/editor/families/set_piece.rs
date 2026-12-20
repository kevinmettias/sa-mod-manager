//! The set-piece block: scripted traffic set pieces.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, array_base, field, resolve_table_field,
};
use super::{SaSaveFile, AppError};

pub(super) const SET_PIECE_BLOCK: usize = 17;

pub(super) const SET_PIECE_HEADER: usize = 4;

pub(super) const SET_PIECE_BYTES: usize = 0x20;

pub(super) const SET_PIECE_CAPACITY: usize = 210;

pub(super) const SET_PIECE_FIELDS: [(&str, usize, FieldKind); 14] = [
    ("last_activation", 0x00, FieldKind::U32),
    ("x1", 0x04, FieldKind::U16),
    ("y1", 0x06, FieldKind::U16),
    ("x2", 0x08, FieldKind::U16),
    ("y2", 0x0A, FieldKind::U16),
    ("vehicle_a_x", 0x0C, FieldKind::U16),
    ("vehicle_a_y", 0x0E, FieldKind::U16),
    ("vehicle_a_dir_x", 0x10, FieldKind::U16),
    ("vehicle_a_dir_y", 0x12, FieldKind::U16),
    ("vehicle_b_x", 0x14, FieldKind::U16),
    ("vehicle_b_y", 0x16, FieldKind::U16),
    ("vehicle_b_dir_x", 0x18, FieldKind::U16),
    ("vehicle_b_dir_y", 0x1A, FieldKind::U16),
    ("trigger_type", 0x1C, FieldKind::U8),
];

pub(super) fn resolve_set_piece(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    if parts.get(1).copied() == Some("count")
    {
        return field(save, address, SET_PIECE_BLOCK, 0, FieldKind::U32, 0);
    }
    let index = address_index(parts, 1)?;
    let Some(base) = array_base(
        save,
        SET_PIECE_BLOCK,
        index,
        SET_PIECE_CAPACITY,
        SET_PIECE_BYTES,
        SET_PIECE_HEADER,
    ) else {
        return Err(AppError::Usage(format!(
            "set_piece {index} does not exist; block 17 holds {SET_PIECE_CAPACITY}"
        )));
    };
    let name = parts.get(2).copied().unwrap_or("");
    return resolve_table_field(save, address, SET_PIECE_BLOCK, base, &SET_PIECE_FIELDS, name);
}
