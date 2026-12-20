//! The entry-exit (enex) block: its records and their terminator.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, array_base, field, payload_u32, resolve_table_field,
    unknown_address,
};
use super::{SaSaveFile, AppError};

pub(super) const ENEX_BLOCK: usize = 25;

pub(super) const ENEX_RECORD_FIELDS: [(&str, usize, FieldKind); 3] = [
    ("source", 0x00, FieldKind::U16),
    ("flags", 0x02, FieldKind::U16),
    ("destination", 0x04, FieldKind::U16),
];

pub(super) const ENEX_RECORD_BYTES: usize = 6;

pub(super) const ENEX_TERMINATOR: usize = 2;

pub(super) fn enex_record_limit(save: &SaSaveFile) -> (usize, usize)
{
    let count = payload_u32(save, ENEX_BLOCK, 0);
    let records_base = 4usize.saturating_add(count.saturating_mul(2));
    let payload_len = save.payload(ENEX_BLOCK).len();
    let records = payload_len
        .saturating_sub(records_base)
        .saturating_sub(ENEX_TERMINATOR)
        / ENEX_RECORD_BYTES;
    return (records_base, records);
}

pub(super) fn resolve_enex(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    match parts.get(1).copied().unwrap_or("")
    {
        "path" =>
        {
            let which = address_index(parts, 2)?;
            let count = payload_u32(save, ENEX_BLOCK, 0);
            let Some(offset) = array_base(save, ENEX_BLOCK, which, count, 2, 4) else {
                return Err(AppError::Usage(format!(
                    "enex.path {which} does not exist; the save holds {count}"
                )));
            };
            field(save, address, ENEX_BLOCK, offset, FieldKind::U16, 0)
        }
        "record" =>
        {
            let index = address_index(parts, 2)?;
            let (base, count) = enex_record_limit(save);
            let Some(entry) = array_base(save, ENEX_BLOCK, index, count, ENEX_RECORD_BYTES, base)
            else {
                return Err(AppError::Usage(format!(
                    "enex.record {index} does not exist; the save holds {count}"
                )));
            };
            let name = parts.get(3).copied().unwrap_or("");
            return resolve_table_field(
                save,
                address,
                ENEX_BLOCK,
                entry,
                &ENEX_RECORD_FIELDS,
                name,
            );
        }
        _ => Err(unknown_address(address)),
    }
}
