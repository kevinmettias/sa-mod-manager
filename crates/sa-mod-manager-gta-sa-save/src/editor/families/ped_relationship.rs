//! The ped-relationship block: how each ped type regards the others.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, array_base, resolve_table_field,
};
use super::{SaSaveFile, AppError};

pub(super) const PED_REL_BLOCK: usize = 19;

pub(super) const PED_REL_BYTES: usize = 0x14;

pub(super) const PED_REL_CAPACITY: usize = 32;

pub(super) const PED_REL_FIELDS: [(&str, usize, FieldKind); 5] = [
    ("respect", 0x00, FieldKind::U32),
    ("like", 0x04, FieldKind::U32),
    ("unused", 0x08, FieldKind::U32),
    ("dislike", 0x0C, FieldKind::U32),
    ("hate", 0x10, FieldKind::U32),
];

pub(super) fn resolve_ped_relationship(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    let index = address_index(parts, 1)?;
    let Some(base) = array_base(
        save,
        PED_REL_BLOCK,
        index,
        PED_REL_CAPACITY,
        PED_REL_BYTES,
        0,
    ) else {
        return Err(AppError::Usage(format!(
            "ped_relationship {index} does not exist; block 19 holds {PED_REL_CAPACITY}"
        )));
    };
    let name = parts.get(2).copied().unwrap_or("");
    return resolve_table_field(save, address, PED_REL_BLOCK, base, &PED_REL_FIELDS, name);
}
