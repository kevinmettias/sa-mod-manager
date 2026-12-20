//! The gang block: one record per gang.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, array_base, resolve_table_field,
};
use super::{SaSaveFile, AppError};

pub(super) const GANG_BLOCK: usize = 11;

pub(super) const GANG_BYTES: usize = 0x10;

pub(super) const GANG_CAPACITY: usize = 10;

pub(super) const GANG_FIELDS: [(&str, usize, FieldKind); 4] = [
    ("ped_model_override", 0x00, FieldKind::U8),
    ("weapon_a", 0x04, FieldKind::U32),
    ("weapon_b", 0x08, FieldKind::U32),
    ("weapon_c", 0x0C, FieldKind::U32),
];

pub(super) fn resolve_gang(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    let index = address_index(parts, 1)?;
    let Some(base) = array_base(save, GANG_BLOCK, index, GANG_CAPACITY, GANG_BYTES, 0) else {
        return Err(AppError::Usage(format!(
            "gang {index} does not exist; block 11 holds {GANG_CAPACITY}"
        )));
    };
    let name = parts.get(2).copied().unwrap_or("");
    return resolve_table_field(save, address, GANG_BLOCK, base, &GANG_FIELDS, name);
}
