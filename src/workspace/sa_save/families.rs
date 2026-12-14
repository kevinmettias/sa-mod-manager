//! Named fields for the remaining small blocks: game logic (4), paths (5),
//! restart locations (8), gangs (11), set pieces (17), ped relationships (19),
//! IPL flags (21), shopping (22), ENEX (25), radio (26) and 3D markers (27).

use crate::prelude::*;

use super::address::{FieldKind, ResolvedField};
use super::schema::{
    address_index, array_base, field, lookup, payload_u16, payload_u32, resolve_table_field,
    unknown_address,
};

const LOGIC_BLOCK: usize = 4;
const LOGIC_HEADER: usize = 0x0B;
const AFTER_DEATH_BYTES: usize = 0x10;
const LOGIC_FIELDS: [(&str, usize, FieldKind); 4] = [
    ("lose_stuff_after_wasted", 0x04, FieldKind::Bool),
    ("lose_stuff_after_busted", 0x05, FieldKind::Bool),
    ("game_state", 0x06, FieldKind::U8),
    ("last_event_time", 0x07, FieldKind::U32),
];
const AFTER_DEATH_FIELDS: [(&str, usize, FieldKind); 4] = [
    ("x", 0x00, FieldKind::F32),
    ("y", 0x04, FieldKind::F32),
    ("z", 0x08, FieldKind::F32),
    ("angle", 0x0C, FieldKind::F32),
];

const PATH_BLOCK: usize = 5;
const PATH_HEADER: usize = 4;
const PATH_BYTES: usize = 0x1C;
const PATH_FIELDS: [(&str, usize, FieldKind); 7] = [
    ("x1", 0x00, FieldKind::F32),
    ("x2", 0x04, FieldKind::F32),
    ("y1", 0x08, FieldKind::F32),
    ("y2", 0x0C, FieldKind::F32),
    ("z1", 0x10, FieldKind::F32),
    ("z2", 0x14, FieldKind::F32),
    ("flags", 0x18, FieldKind::U32),
];

const RESTART_BLOCK: usize = 8;
const RESTART_BYTES: usize = 0x14;
const RESTART_ENTRY_FIELDS: [(&str, usize, FieldKind); 5] = [
    ("x", 0x00, FieldKind::F32),
    ("y", 0x04, FieldKind::F32),
    ("z", 0x08, FieldKind::F32),
    ("heading", 0x0C, FieldKind::F32),
    ("town", 0x10, FieldKind::U32),
];
const RESTART_OVERRIDE_FIELDS: [(&str, usize, FieldKind); 16] = [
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

const GANG_BLOCK: usize = 11;
const GANG_BYTES: usize = 0x10;
const GANG_CAPACITY: usize = 10;
const GANG_FIELDS: [(&str, usize, FieldKind); 4] = [
    ("ped_model_override", 0x00, FieldKind::U8),
    ("weapon_a", 0x04, FieldKind::U32),
    ("weapon_b", 0x08, FieldKind::U32),
    ("weapon_c", 0x0C, FieldKind::U32),
];

const SET_PIECE_BLOCK: usize = 17;
const SET_PIECE_HEADER: usize = 4;
const SET_PIECE_BYTES: usize = 0x20;
const SET_PIECE_CAPACITY: usize = 210;
const SET_PIECE_FIELDS: [(&str, usize, FieldKind); 14] = [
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

const PED_REL_BLOCK: usize = 19;
const PED_REL_BYTES: usize = 0x14;
const PED_REL_CAPACITY: usize = 32;
const PED_REL_FIELDS: [(&str, usize, FieldKind); 5] = [
    ("respect", 0x00, FieldKind::U32),
    ("like", 0x04, FieldKind::U32),
    ("unused", 0x08, FieldKind::U32),
    ("dislike", 0x0C, FieldKind::U32),
    ("hate", 0x10, FieldKind::U32),
];

const IPL_BLOCK: usize = 21;
const IPL_FLAG_OFFSET: usize = 4;
const IPL_FLAGS: usize = 255;

const SHOPPING_BLOCK: usize = 22;
const SHOPPING_FLAG_OFFSET: usize = 8;

const ENEX_BLOCK: usize = 25;
const ENEX_RECORD_FIELDS: [(&str, usize, FieldKind); 3] = [
    ("source", 0x00, FieldKind::U16),
    ("flags", 0x02, FieldKind::U16),
    ("destination", 0x04, FieldKind::U16),
];
const ENEX_RECORD_BYTES: usize = 6;
const ENEX_TERMINATOR: usize = 2;

const RADIO_BLOCK: usize = 26;
const RADIO_FLAG_OFFSET: usize = 0xEE0;
const RADIO_FLAGS: usize = 23;
const RADIO_TAIL_FIELDS: [(&str, usize, FieldKind); 5] = [
    ("updated_month", 0xEF7, FieldKind::U8),
    ("updated_hour", 0xEF8, FieldKind::U8),
    ("hours_to_next_update", 0xEF9, FieldKind::U8),
    ("updating_flag", 0xEFA, FieldKind::U8),
    ("last_updated_stat", 0xEFB, FieldKind::U8),
];

const MARKER_BLOCK: usize = 27;
const MARKER_BYTES: usize = 0x1C;
const MARKER_CAPACITY: usize = 5;
const MARKER_FIELDS: [(&str, usize, FieldKind); 7] = [
    ("exists", 0x00, FieldKind::U32),
    ("x", 0x04, FieldKind::F32),
    ("y", 0x08, FieldKind::F32),
    ("z", 0x0C, FieldKind::F32),
    ("color_r", 0x10, FieldKind::U32),
    ("color_g", 0x14, FieldKind::U32),
    ("color_b", 0x18, FieldKind::U32),
];

/// Resolve one of the small-block address families.
pub(crate) fn resolve(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<Option<ResolvedField>, AppError>
{
    return match parts.first().copied().unwrap_or("")
    {
        "game_logic" => resolve_game_logic(save, address, parts).map(Some),
        "path" => resolve_path(save, address, parts).map(Some),
        "restart" => resolve_restart(save, address, parts).map(Some),
        "gang" => resolve_gang(save, address, parts).map(Some),
        "set_piece" => resolve_set_piece(save, address, parts).map(Some),
        "ped_relationship" => resolve_ped_relationship(save, address, parts).map(Some),
        "ipl" => resolve_ipl(save, address, parts).map(Some),
        "shopping" => resolve_shopping(save, address, parts).map(Some),
        "enex" => resolve_enex(save, address, parts).map(Some),
        "radio" => resolve_radio(save, address, parts).map(Some),
        "marker" => resolve_marker(save, address, parts).map(Some),
        _ => Ok(None),
    };
}

fn resolve_game_logic(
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

fn resolve_path(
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

fn restart_counts(save: &SaSaveFile) -> (usize, usize, usize)
{
    let wasted = payload_u16(save, RESTART_BLOCK, 0);
    let busted_offset = 2usize.saturating_add(wasted.saturating_mul(RESTART_BYTES));
    let busted = payload_u16(save, RESTART_BLOCK, busted_offset);
    let override_base = busted_offset
        .saturating_add(2)
        .saturating_add(busted.saturating_mul(RESTART_BYTES));
    return (wasted, busted, override_base);
}

fn resolve_restart(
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

fn resolve_gang(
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

fn resolve_set_piece(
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

fn resolve_ped_relationship(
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

fn resolve_ipl(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    match parts.get(1).copied().unwrap_or("")
    {
        "limit" => field(save, address, IPL_BLOCK, 0, FieldKind::U32, 0),
        "flag" =>
        {
            let which = address_index(parts, 2)?;
            if which >= IPL_FLAGS
            {
                return Err(AppError::Usage(format!(
                    "ipl.flag {which} is not 0..{}",
                    IPL_FLAGS.saturating_sub(1)
                )));
            }
            field(
                save,
                address,
                IPL_BLOCK,
                IPL_FLAG_OFFSET.saturating_add(which),
                FieldKind::U8,
                0,
            )
        }
        _ => Err(unknown_address(address)),
    }
}

fn resolve_shopping(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    match parts.get(1).copied().unwrap_or("")
    {
        "count" => field(save, address, SHOPPING_BLOCK, 0, FieldKind::U32, 0),
        "size" => field(save, address, SHOPPING_BLOCK, 4, FieldKind::U32, 0),
        "flag" =>
        {
            let count = payload_u32(save, SHOPPING_BLOCK, 0);
            let size = payload_u32(save, SHOPPING_BLOCK, 4);
            if count != 0
            {
                return Err(AppError::Usage(
                    "shopping flags are stored only when the entry count is zero".to_string(),
                ));
            }
            let which = address_index(parts, 2)?;
            if which >= size
            {
                return Err(AppError::Usage(format!(
                    "shopping.flag {which} is not 0..{}",
                    size.saturating_sub(1)
                )));
            }
            let offset = SHOPPING_FLAG_OFFSET.saturating_add(which);
            if offset >= save.payload(SHOPPING_BLOCK).len()
            {
                return Err(AppError::Usage(format!(
                    "shopping.flag {which} lies past block 22's payload"
                )));
            }
            field(save, address, SHOPPING_BLOCK, offset, FieldKind::U8, 0)
        }
        _ => Err(unknown_address(address)),
    }
}

fn enex_record_limit(save: &SaSaveFile) -> (usize, usize)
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

fn resolve_enex(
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

fn resolve_radio(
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

fn resolve_marker(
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

/// Every named address these families contribute to the dump/diff/UI listing.
pub(crate) fn enumerate(save: &SaSaveFile, out: &mut Vec<String>)
{
    out.push("game_logic.count".to_string());
    for (name, _, _) in LOGIC_FIELDS
    {
        out.push(format!("game_logic.{name}"));
    }
    let after_death = save
        .payload(LOGIC_BLOCK)
        .len()
        .saturating_sub(LOGIC_HEADER)
        / AFTER_DEATH_BYTES;
    for index in 0..after_death
    {
        for (name, _, _) in AFTER_DEATH_FIELDS
        {
            out.push(format!("game_logic.after_death.{index}.{name}"));
        }
    }
    out.push("path.count".to_string());
    let paths = save
        .payload(PATH_BLOCK)
        .len()
        .saturating_sub(PATH_HEADER)
        / PATH_BYTES;
    for index in 0..paths
    {
        for (name, _, _) in PATH_FIELDS
        {
            out.push(format!("path.{index}.{name}"));
        }
    }
    let (wasted, busted, _) = restart_counts(save);
    for (kind, count) in [("wasted", wasted), ("busted", busted)]
    {
        for index in 0..count
        {
            for (name, _, _) in RESTART_ENTRY_FIELDS
            {
                out.push(format!("restart.{kind}.{index}.{name}"));
            }
        }
    }
    for (name, _, _) in RESTART_OVERRIDE_FIELDS
    {
        out.push(format!("restart.override.{name}"));
    }
    for index in 0..GANG_CAPACITY
    {
        for (name, _, _) in GANG_FIELDS
        {
            out.push(format!("gang.{index}.{name}"));
        }
    }
    out.push("set_piece.count".to_string());
    for index in 0..SET_PIECE_CAPACITY
    {
        for (name, _, _) in SET_PIECE_FIELDS
        {
            out.push(format!("set_piece.{index}.{name}"));
        }
    }
    for index in 0..PED_REL_CAPACITY
    {
        for (name, _, _) in PED_REL_FIELDS
        {
            out.push(format!("ped_relationship.{index}.{name}"));
        }
    }
    out.push("ipl.limit".to_string());
    for which in 0..IPL_FLAGS
    {
        out.push(format!("ipl.flag.{which}"));
    }
    out.push("shopping.count".to_string());
    out.push("shopping.size".to_string());
    if payload_u32(save, SHOPPING_BLOCK, 0) == 0
    {
        let size = payload_u32(save, SHOPPING_BLOCK, 4);
        for which in 0..size
        {
            out.push(format!("shopping.flag.{which}"));
        }
    }
    let enex_paths = payload_u32(save, ENEX_BLOCK, 0);
    for which in 0..enex_paths
    {
        out.push(format!("enex.path.{which}"));
    }
    let (_, enex_records) = enex_record_limit(save);
    for index in 0..enex_records
    {
        for (name, _, _) in ENEX_RECORD_FIELDS
        {
            out.push(format!("enex.record.{index}.{name}"));
        }
    }
    for which in 0..RADIO_FLAGS
    {
        out.push(format!("radio.flag.{which}"));
    }
    for (name, _, _) in RADIO_TAIL_FIELDS
    {
        out.push(format!("radio.{name}"));
    }
    for index in 0..MARKER_CAPACITY
    {
        for (name, _, _) in MARKER_FIELDS
        {
            out.push(format!("marker.{index}.{name}"));
        }
    }
}
