//! The restart block: restart point counts, entries and the one-shot override.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, array_base, field, lookup, payload_u16, resolve_table_field,
    unknown_address,
};
use super::{SaSaveFile, AppError};

pub(super) const RESTART_BLOCK: usize = 8;

pub(super) const RESTART_BYTES: usize = 0x14;

pub(super) const RESTART_ENTRY_FIELDS: [(&str, usize, FieldKind); 5] = [
    ("x", 0x00, FieldKind::F32),
    ("y", 0x04, FieldKind::F32),
    ("z", 0x08, FieldKind::F32),
    ("heading", 0x0C, FieldKind::F32),
    ("town", 0x10, FieldKind::U32),
];

pub(super) const RESTART_OVERRIDE_FIELDS: [(&str, usize, FieldKind); 16] = [
    ("enabled", 0x00, FieldKind::Bool),
    ("x", 0x01, FieldKind::F32),
    ("y", 0x05, FieldKind::F32),
    ("z", 0x09, FieldKind::F32),
    ("fade_in_death", 0x0D, FieldKind::Bool),
    ("fade_in_arrest", 0x0E, FieldKind::Bool),
    ("hospital_x", 0x0F, FieldKind::F32),
    ("hospital_y", 0x13, FieldKind::F32),
    ("hospital_z", 0x17, FieldKind::F32),
    ("hospital_radius", 0x1B, FieldKind::F32),
    ("hospital_heading", 0x1F, FieldKind::F32),
    ("police_x", 0x23, FieldKind::F32),
    ("police_y", 0x27, FieldKind::F32),
    ("police_z", 0x2B, FieldKind::F32),
    ("police_radius", 0x2F, FieldKind::F32),
    ("police_heading", 0x33, FieldKind::F32),
];

pub(super) fn restart_counts(save: &SaSaveFile) -> (usize, usize, usize)
{
    let wasted = payload_u16(save, RESTART_BLOCK, 0);
    let busted_offset = 2usize.saturating_add(wasted.saturating_mul(RESTART_BYTES));
    let busted = payload_u16(save, RESTART_BLOCK, busted_offset);
    let override_base = busted_offset
        .saturating_add(2)
        .saturating_add(busted.saturating_mul(RESTART_BYTES));
    return (wasted, busted, override_base);
}

pub(super) fn resolve_restart(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    let (wasted, busted, override_base) = restart_counts(save);
    match parts.get(1).copied().unwrap_or("")
    {
        "override" =>
        {
            let name = parts.get(2).copied().unwrap_or("");
            if let Some((offset, kind)) = lookup(&RESTART_OVERRIDE_FIELDS, name)
            {
                return field(
                    save,
                    address,
                    RESTART_BLOCK,
                    override_base.saturating_add(offset),
                    kind,
                    0,
                );
            }
            return Err(unknown_address(address));
        }
        kind @ ("wasted" | "busted") =>
        {
            let index = address_index(parts, 2)?;
            let (count, base) = if kind == "wasted"
            {
                (wasted, 2usize)
            }
            else
            {
                let offset = 2usize.saturating_add(wasted.saturating_mul(RESTART_BYTES));
                (busted, offset.saturating_add(2))
            };
            let Some(entry) = array_base(save, RESTART_BLOCK, index, count, RESTART_BYTES, base)
            else {
                return Err(AppError::Usage(format!(
                    "restart.{kind} {index} does not exist; the save holds {count}"
                )));
            };
            let name = parts.get(3).copied().unwrap_or("");
            return resolve_table_field(
                save,
                address,
                RESTART_BLOCK,
                entry,
                &RESTART_ENTRY_FIELDS,
                name,
            );
        }
        _ => Err(unknown_address(address)),
    }
}
