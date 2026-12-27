//! Named fields for the world-state arrays: pickups (block 6), radar blips
//! (block 9), zones (block 10) and car generators/number plates (block 12).

use crate::prelude::*;

use super::address::{FieldKind, ResolvedField};
use super::schema::{
    address_index, array_base, field, payload_u16, payload_u32, resolve_table_field,
    unknown_address,
};

const PICKUP_BLOCK: usize = 6;
const PICKUP_BYTES: usize = 0x20;
pub(super) const PICKUP_CAPACITY: usize = 620;
const PICKUP_ACTIVE_COUNT: usize = 0x4D80;
const PICKUP_MESSAGE_COUNTER: usize = 0x4D82;
const PICKUP_PICKED_UP: usize = 0x4D83;
const PICKUP_PICKED_UP_CAPACITY: usize = 20;

const PICKUP_FIELDS: [(&str, usize, FieldKind); 12] = [
    ("asset_value", 0x00, FieldKind::F32),
    ("object_ptr", 0x04, FieldKind::U32),
    ("ammo", 0x08, FieldKind::U32),
    ("timer", 0x0C, FieldKind::U32),
    ("x", 0x10, FieldKind::U16),
    ("y", 0x12, FieldKind::U16),
    ("z", 0x14, FieldKind::U16),
    ("asset_rate", 0x16, FieldKind::U16),
    ("model", 0x18, FieldKind::U16),
    ("index", 0x1A, FieldKind::U16),
    ("type", 0x1C, FieldKind::U8),
    ("flags", 0x1D, FieldKind::U8),
];

const BLIP_BLOCK: usize = 9;
const BLIP_BYTES: usize = 0x28;
const BLIP_CAPACITY: usize = 175;

const BLIP_FIELDS: [(&str, usize, FieldKind); 11] = [
    ("color", 0x00, FieldKind::U32),
    ("entity_handle", 0x04, FieldKind::U32),
    ("x", 0x08, FieldKind::F32),
    ("y", 0x0C, FieldKind::F32),
    ("z", 0x10, FieldKind::F32),
    ("index", 0x14, FieldKind::U16),
    ("sphere_offset", 0x18, FieldKind::F32),
    ("icon_size", 0x1C, FieldKind::U16),
    ("enex_marker", 0x20, FieldKind::U32),
    ("icon_id", 0x24, FieldKind::U8),
    ("properties", 0x25, FieldKind::U16),
];

const ZONE_BLOCK: usize = 10;
const ZONE_HEADER: usize = 0x0A;
const ZONE_INFO_BYTES: usize = 0x20;
const ZONE_POP_BYTES: usize = 0x11;
const ZONE_FOG_BYTES: usize = 100;
const ZONE_GANGS: usize = 10;

const ZONE_INFO_FIELDS: [(&str, usize, FieldKind); 11] = [
    ("name", 0x00, FieldKind::Text),
    ("gxt_key", 0x08, FieldKind::Text),
    ("x1", 0x10, FieldKind::U16),
    ("y1", 0x12, FieldKind::U16),
    ("z1", 0x14, FieldKind::U16),
    ("x2", 0x16, FieldKind::U16),
    ("y2", 0x18, FieldKind::U16),
    ("z2", 0x1A, FieldKind::U16),
    ("id", 0x1C, FieldKind::U16),
    ("type", 0x1E, FieldKind::U8),
    ("island", 0x1F, FieldKind::U8),
];

const ZONE_POP_FIELDS: [(&str, usize, FieldKind); 7] = [
    ("dealer", 0x0A, FieldKind::U8),
    ("color_r", 0x0B, FieldKind::U8),
    ("color_g", 0x0C, FieldKind::U8),
    ("color_b", 0x0D, FieldKind::U8),
    ("color_a", 0x0E, FieldKind::U8),
    ("popcycle_group", 0x0F, FieldKind::U8),
    ("ped_related", 0x10, FieldKind::U8),
];

const CARGEN_BLOCK: usize = 12;
const CARGEN_HEADER: usize = 0x06;
const CARGEN_BYTES: usize = 0x22;
const CARGEN_TRAILER: usize = 0xF4;
const NUMBERPLATE_BYTES: usize = 0x10;
const NUMBERPLATE_CAPACITY: usize = 15;

const CARGEN_FIELDS: [(&str, usize, FieldKind); 18] = [
    ("index", 0x00, FieldKind::U16),
    ("model", 0x02, FieldKind::U16),
    ("color_1", 0x04, FieldKind::U8),
    ("color_2", 0x05, FieldKind::U8),
    ("x", 0x06, FieldKind::U16),
    ("y", 0x08, FieldKind::U16),
    ("z", 0x0A, FieldKind::U16),
    ("heading", 0x0C, FieldKind::U8),
    ("alarm_chance", 0x0D, FieldKind::U8),
    ("locked_chance", 0x0E, FieldKind::U8),
    ("flags", 0x0F, FieldKind::U8),
    ("setting", 0x10, FieldKind::U16),
    ("monetary_value", 0x12, FieldKind::U16),
    ("timer", 0x16, FieldKind::U32),
    ("activity", 0x1A, FieldKind::U16),
    ("cars_to_generate", 0x1C, FieldKind::U16),
    ("ipl_stream", 0x1E, FieldKind::U8),
    ("allocation_flag", 0x1F, FieldKind::U8),
];

/// Resolve one of the world-array address families.
pub fn resolve(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<Option<ResolvedField>, AppError>
{
    return match parts.first().copied().unwrap_or("")
    {
        "pickup" => resolve_pickup(save, address, parts).map(Some),
        "blip" => resolve_blip(save, address, parts).map(Some),
        "zone" => resolve_zone(save, address, parts).map(Some),
        "car_generator" => resolve_car_generator(save, address, parts).map(Some),
        "numberplate" => resolve_numberplate(save, address, parts).map(Some),
        _ => Ok(None),
    };
}

fn resolve_pickup(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    match parts.get(1).copied().unwrap_or("")
    {
        "active_count" => field(save, address, PICKUP_BLOCK, PICKUP_ACTIVE_COUNT, FieldKind::U16, 0),
        "message_counter" =>
        {
            field(save, address, PICKUP_BLOCK, PICKUP_MESSAGE_COUNTER, FieldKind::U8, 0)
        }
        "picked_up" =>
        {
            let which = address_index(parts, 2)?;
            if which >= PICKUP_PICKED_UP_CAPACITY
            {
                return Err(AppError::Usage(format!(
                    "pickup.picked_up {which} is not 0..{}",
                    PICKUP_PICKED_UP_CAPACITY.saturating_sub(1)
                )));
            }
            field(
                save,
                address,
                PICKUP_BLOCK,
                PICKUP_PICKED_UP.saturating_add(which.saturating_mul(4)),
                FieldKind::U32,
                0,
            )
        }
        _ =>
        {
            let index = address_index(parts, 1)?;
            let Some(base) = array_base(
                save,
                PICKUP_BLOCK,
                index,
                PICKUP_CAPACITY,
                PICKUP_BYTES,
                0,
            ) else {
                return Err(AppError::Usage(format!(
                    "pickup {index} does not exist; block 6 holds {PICKUP_CAPACITY}"
                )));
            };
            let name = parts.get(2).copied().unwrap_or("");
            resolve_table_field(save, address, PICKUP_BLOCK, base, &PICKUP_FIELDS, name)
        }
    }
}

fn resolve_blip(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    let index = address_index(parts, 1)?;
    let Some(base) = array_base(save, BLIP_BLOCK, index, BLIP_CAPACITY, BLIP_BYTES, 0) else {
        return Err(AppError::Usage(format!(
            "blip {index} does not exist; block 9 holds {BLIP_CAPACITY}"
        )));
    };
    let name = parts.get(2).copied().unwrap_or("");
    return resolve_table_field(save, address, BLIP_BLOCK, base, &BLIP_FIELDS, name);
}

fn zone_layout(save: &SaSaveFile) -> (usize, usize, usize, usize, usize, usize, usize)
{
    let info_count = payload_u16(save, ZONE_BLOCK, 4);
    let pop_count = payload_u16(save, ZONE_BLOCK, 6);
    let map_count = payload_u16(save, ZONE_BLOCK, 8);
    let info_base = ZONE_HEADER;
    let pop_base = info_base.saturating_add(info_count.saturating_mul(ZONE_INFO_BYTES));
    let map_base = pop_base.saturating_add(pop_count.saturating_mul(ZONE_POP_BYTES));
    let fog_base = map_base.saturating_add(map_count.saturating_mul(ZONE_INFO_BYTES));
    return (info_count, pop_count, map_count, info_base, pop_base, map_base, fog_base);
}

fn resolve_zone(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    let (info_count, pop_count, map_count, info_base, pop_base, map_base, fog_base) =
        zone_layout(save);
    match parts.get(1).copied().unwrap_or("")
    {
        "current_town" => field(save, address, ZONE_BLOCK, 0, FieldKind::U32, 0),
        "opened_map_sectors" =>
        {
            let offset = fog_base.saturating_add(ZONE_FOG_BYTES);
            field(save, address, ZONE_BLOCK, offset, FieldKind::U32, 0)
        }
        "fog" =>
        {
            let which = address_index(parts, 2)?;
            if which >= ZONE_FOG_BYTES
            {
                return Err(AppError::Usage(format!(
                    "zone.fog {which} is not 0..{}",
                    ZONE_FOG_BYTES.saturating_sub(1)
                )));
            }
            field(
                save,
                address,
                ZONE_BLOCK,
                fog_base.saturating_add(which),
                FieldKind::U8,
                0,
            )
        }
        array @ ("info" | "pop" | "map") =>
        {
            let index = address_index(parts, 2)?;
            let (count, base, stride, table): (usize, usize, usize, &[(&str, usize, FieldKind)]) =
                match array
                {
                    "info" => (info_count, info_base, ZONE_INFO_BYTES, &ZONE_INFO_FIELDS),
                    "pop" => (pop_count, pop_base, ZONE_POP_BYTES, &ZONE_POP_FIELDS),
                    _ => (map_count, map_base, ZONE_INFO_BYTES, &ZONE_INFO_FIELDS),
                };
            let Some(entry) = array_base(save, ZONE_BLOCK, index, count, stride, base) else {
                return Err(AppError::Usage(format!(
                    "zone.{array} {index} does not exist; the save holds {count}"
                )));
            };
            let name = parts.get(3).copied().unwrap_or("");
            // The save layout has the ten strengths as `gang_0` to `gang_9`.
            let written = match name.strip_prefix("gang_")
            {
                Some(gang) => gang.parse().ok(),
                None if name == "gang" => Some(address_index(parts, 4)?),
                None => None,
            };
            if array == "pop" && let Some(gang) = written
            {
                if gang >= ZONE_GANGS
                {
                    return Err(AppError::Usage(format!(
                        "zone.pop gang {gang} is not 0..{}",
                        ZONE_GANGS.saturating_sub(1)
                    )));
                }
                return field(
                    save,
                    address,
                    ZONE_BLOCK,
                    entry.saturating_add(gang),
                    FieldKind::U8,
                    0,
                );
            }
            return resolve_table_field(save, address, ZONE_BLOCK, entry, table, name);
        }
        _ => Err(unknown_address(address)),
    }
}

fn resolve_car_generator(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    if parts.get(1).copied() == Some("count")
    {
        return field(save, address, CARGEN_BLOCK, 0, FieldKind::U32, 0);
    }
    let index = address_index(parts, 1)?;
    let count = payload_u32(save, CARGEN_BLOCK, 0);
    let Some(base) = array_base(save, CARGEN_BLOCK, index, count, CARGEN_BYTES, CARGEN_HEADER)
    else {
        return Err(AppError::Usage(format!(
            "car_generator {index} does not exist; block 12 holds {count}"
        )));
    };
    let name = parts.get(2).copied().unwrap_or("");
    return resolve_table_field(save, address, CARGEN_BLOCK, base, &CARGEN_FIELDS, name);
}

fn np_base(save: &SaSaveFile) -> usize
{
    let count = payload_u32(save, CARGEN_BLOCK, 0);
    return CARGEN_HEADER
        .saturating_add(count.saturating_mul(CARGEN_BYTES))
        .min(save.payload(CARGEN_BLOCK).len().saturating_sub(CARGEN_TRAILER));
}

fn resolve_numberplate(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    let base = np_base(save);
    match parts.get(1).copied().unwrap_or("")
    {
        "count" => field(save, address, CARGEN_BLOCK, base, FieldKind::U32, 0),
        _ =>
        {
            let index = address_index(parts, 1)?;
            let count = payload_u32(save, CARGEN_BLOCK, base);
            let Some(entry) = array_base(
                save,
                CARGEN_BLOCK,
                index,
                count,
                NUMBERPLATE_BYTES,
                base.saturating_add(4),
            ) else {
                return Err(AppError::Usage(format!(
                    "numberplate {index} does not exist; block 12 holds {count}"
                )));
            };
            match parts.get(2).copied().unwrap_or("")
            {
                "handle" => field(save, address, CARGEN_BLOCK, entry, FieldKind::U32, 0),
                "text" =>
                {
                    field(save, address, CARGEN_BLOCK, entry.saturating_add(4), FieldKind::Text, 8)
                }
                _ => Err(unknown_address(address)),
            }
        }
    }
}

/// Every named address these families contribute to the dump/diff/UI listing.
pub fn enumerate(save: &SaSaveFile, out: &mut Vec<String>)
{
    out.push("pickup.active_count".to_string());
    out.push("pickup.message_counter".to_string());
    for which in 0..PICKUP_PICKED_UP_CAPACITY
    {
        out.push(format!("pickup.picked_up.{which}"));
    }
    for index in 0..PICKUP_CAPACITY
    {
        for (name, _, _) in PICKUP_FIELDS
        {
            out.push(format!("pickup.{index}.{name}"));
        }
    }
    for index in 0..BLIP_CAPACITY
    {
        for (name, _, _) in BLIP_FIELDS
        {
            out.push(format!("blip.{index}.{name}"));
        }
    }
    let (info_count, pop_count, map_count, _, _, _, _) = zone_layout(save);
    out.push("zone.current_town".to_string());
    out.push("zone.opened_map_sectors".to_string());
    for index in 0..info_count
    {
        for (name, _, _) in ZONE_INFO_FIELDS
        {
            out.push(format!("zone.info.{index}.{name}"));
        }
    }
    for index in 0..pop_count
    {
        for gang in 0..ZONE_GANGS
        {
            out.push(format!("zone.pop.{index}.gang.{gang}"));
        }
        for (name, _, _) in ZONE_POP_FIELDS
        {
            out.push(format!("zone.pop.{index}.{name}"));
        }
    }
    for index in 0..map_count
    {
        for (name, _, _) in ZONE_INFO_FIELDS
        {
            out.push(format!("zone.map.{index}.{name}"));
        }
    }
    for which in 0..ZONE_FOG_BYTES
    {
        out.push(format!("zone.fog.{which}"));
    }
    out.push("car_generator.count".to_string());
    let count = payload_u32(save, CARGEN_BLOCK, 0);
    for index in 0..count
    {
        for (name, _, _) in CARGEN_FIELDS
        {
            out.push(format!("car_generator.{index}.{name}"));
        }
    }
    let base = np_base(save);
    out.push("numberplate.count".to_string());
    let plates = payload_u32(save, CARGEN_BLOCK, base).min(NUMBERPLATE_CAPACITY);
    for index in 0..plates
    {
        out.push(format!("numberplate.{index}.handle"));
        out.push(format!("numberplate.{index}.text"));
    }
}
