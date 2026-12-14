//! The game-logic block: its header fields and what happens after death or arrest.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, array_base, field, lookup, resolve_table_field,
    unknown_address,
};
use super::{SaSaveFile, AppError};

pub(super) const LOGIC_BLOCK: usize = 4;

pub(super) const LOGIC_HEADER: usize = 0x0B;

pub(super) const AFTER_DEATH_BYTES: usize = 0x10;

pub(super) const LOGIC_FIELDS: [(&str, usize, FieldKind); 4] = [
    ("lose_stuff_after_wasted", 0x04, FieldKind::Bool),
    ("lose_stuff_after_busted", 0x05, FieldKind::Bool),
    ("game_state", 0x06, FieldKind::U8),
    ("last_event_time", 0x07, FieldKind::U32),
];

pub(super) const AFTER_DEATH_FIELDS: [(&str, usize, FieldKind); 4] = [
    ("x", 0x00, FieldKind::F32),
    ("y", 0x04, FieldKind::F32),
    ("z", 0x08, FieldKind::F32),
    ("angle", 0x0C, FieldKind::F32),
];

pub(super) fn resolve_game_logic(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    let second = parts.get(1).copied().unwrap_or("");
    if second == "count"
    {
        return field(save, address, LOGIC_BLOCK, 0, FieldKind::U32, 0);
    }
    if second == "after_death"
    {
        let index = address_index(parts, 2)?;
        let capacity = save
            .payload(LOGIC_BLOCK)
            .len()
            .saturating_sub(LOGIC_HEADER)
            / AFTER_DEATH_BYTES;
        let Some(base) = array_base(
            save,
            LOGIC_BLOCK,
            index,
            capacity,
            AFTER_DEATH_BYTES,
            LOGIC_HEADER,
        ) else {
            return Err(AppError::Usage(format!(
                "after_death {index} does not exist; the save holds {capacity}"
            )));
        };
        let name = parts.get(3).copied().unwrap_or("");
        return resolve_table_field(save, address, LOGIC_BLOCK, base, &AFTER_DEATH_FIELDS, name);
    }
    let Some((offset, kind)) = lookup(&LOGIC_FIELDS, second) else {
        return Err(unknown_address(address));
    };
    return field(save, address, LOGIC_BLOCK, offset, kind, 0);
}
