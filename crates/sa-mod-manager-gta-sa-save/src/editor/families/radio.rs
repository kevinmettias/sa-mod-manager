//! The radio block: station flags and the tail fields after them.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, field, lookup,
    unknown_address,
};
use super::{SaSaveFile, AppError};

pub(super) const RADIO_BLOCK: usize = 26;

pub(super) const RADIO_FLAG_OFFSET: usize = 0xEE0;

pub(super) const RADIO_FLAGS: usize = 23;

pub(super) const RADIO_TAIL_FIELDS: [(&str, usize, FieldKind); 5] = [
    ("updated_month", 0xEF7, FieldKind::U8),
    ("updated_hour", 0xEF8, FieldKind::U8),
    ("hours_to_next_update", 0xEF9, FieldKind::U8),
    ("updating_flag", 0xEFA, FieldKind::U8),
    ("last_updated_stat", 0xEFB, FieldKind::U8),
];

pub(super) fn resolve_radio(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    match parts.get(1).copied().unwrap_or("")
    {
        "flag" =>
        {
            let which = address_index(parts, 2)?;
            if which >= RADIO_FLAGS
            {
                return Err(AppError::Usage(format!(
                    "radio.flag {which} is not 0..{}",
                    RADIO_FLAGS.saturating_sub(1)
                )));
            }
            field(
                save,
                address,
                RADIO_BLOCK,
                RADIO_FLAG_OFFSET.saturating_add(which),
                FieldKind::U8,
                0,
            )
        }
        tail =>
        {
            let Some((offset, kind)) = lookup(&RADIO_TAIL_FIELDS, tail) else {
                return Err(unknown_address(address));
            };
            field(save, address, RADIO_BLOCK, offset, kind, 0)
        }
    }
}
