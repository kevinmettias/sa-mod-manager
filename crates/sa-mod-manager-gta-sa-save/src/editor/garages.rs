//! Named fields for block 3 (garages and the 80 stored vehicles).
//!
//! Stored vehicles are documented in file order as garage 1/car 1, garage
//! 2/car 1, ... garage 20/car 1, garage 1/car 2, so `stored_car.K` indexes the
//! raw linear array while `garage.G.car.C` maps to `K = C * 20 + G`.

use crate::prelude::*;

use super::address::{FieldKind, ResolvedField};
use super::schema::{
    address_index, array_base, field, lookup, resolve_table_field,
};

/// Block 3 payload size: 50 garages and 80 stored car records.
const BLOCK: usize = 3;
const GARAGE_BYTES: usize = 0x50;
const GARAGE_CAPACITY: usize = 50;
const GARAGES_OFFSET: usize = 0x1427;
const CAR_BYTES: usize = 0x40;
const CAR_CAPACITY: usize = 80;
const CARS_PER_GARAGE: usize = 4;
const CAR_GARAGES: usize = 20;
const CAR_MODS: usize = 15;
const CAR_MODS_OFFSET: usize = 0x14;

const TOP_FIELDS: [(&str, usize, FieldKind); 12] = [
    ("count", 0x00, FieldKind::U32),
    ("free_bombs", 0x04, FieldKind::U8),
    ("free_resprays", 0x05, FieldKind::U8),
    ("resprays_disabled", 0x06, FieldKind::Bool),
    ("banks_vans_collected", 0x0B, FieldKind::U32),
    ("police_cars_collected", 0x0F, FieldKind::U32),
    ("car_type_1_collected", 0x13, FieldKind::U32),
    ("car_type_2_collected", 0x17, FieldKind::U32),
    ("car_type_3_collected", 0x1B, FieldKind::U32),
    ("car_type_4_collected", 0x1F, FieldKind::U32),
    ("last_help_time", 0x23, FieldKind::U32),
    ("cars_collected_legacy", 0x07, FieldKind::U32),
];

const GARAGE_FIELDS: [(&str, usize, FieldKind); 18] = [
    ("type", 0x00, FieldKind::U8),
    ("door_flags", 0x01, FieldKind::U16),
    ("x", 0x04, FieldKind::F32),
    ("y", 0x08, FieldKind::F32),
    ("z", 0x0C, FieldKind::F32),
    ("rot_x", 0x10, FieldKind::F32),
    ("rot_y", 0x14, FieldKind::F32),
    ("rot_z", 0x18, FieldKind::F32),
    ("rot_w", 0x1C, FieldKind::F32),
    ("ceiling", 0x20, FieldKind::F32),
    ("width", 0x24, FieldKind::F32),
    ("depth", 0x28, FieldKind::F32),
    ("min_x", 0x2C, FieldKind::F32),
    ("max_x", 0x30, FieldKind::F32),
    ("min_y", 0x34, FieldKind::F32),
    ("max_y", 0x38, FieldKind::F32),
    ("door_open", 0x3C, FieldKind::F32),
    ("door_timer", 0x40, FieldKind::F32),
];

const GARAGE_NAME_OFFSET: usize = 0x44;
const GARAGE_ORIGINAL_TYPE_OFFSET: usize = 0x4C;

const CAR_FIELDS: [(&str, usize, FieldKind); 17] = [
    ("x", 0x00, FieldKind::F32),
    ("y", 0x04, FieldKind::F32),
    ("z", 0x08, FieldKind::F32),
    ("handling_flags", 0x0C, FieldKind::U32),
    ("proof", 0x10, FieldKind::Bits(0, 5)),
    ("part_flags", 0x10, FieldKind::Bits(5, 3)),
    ("model", 0x12, FieldKind::U16),
    ("primary_color", 0x32, FieldKind::U8),
    ("secondary_color", 0x33, FieldKind::U8),
    ("tertiary_color", 0x34, FieldKind::U8),
    ("quaternary_color", 0x35, FieldKind::U8),
    ("radio_station", 0x36, FieldKind::U8),
    ("variation_1", 0x37, FieldKind::U8),
    ("variation_2", 0x38, FieldKind::U8),
    ("bomb_type", 0x39, FieldKind::U8),
    ("paintjob", 0x3A, FieldKind::U8),
    ("nitrous_count", 0x3B, FieldKind::U8),
];

const CAR_ROTATION: [(&str, usize, FieldKind); 3] = [
    ("rotation_1", 0x3C, FieldKind::U8),
    ("rotation_2", 0x3D, FieldKind::U8),
    ("rotation_3", 0x3E, FieldKind::U8),
];

/// Resolve one of the block 3 address families.
pub fn resolve(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<Option<ResolvedField>, AppError>
{
    return match parts.first().copied().unwrap_or("")
    {
        "garage" => resolve_garage(save, address, parts).map(Some),
        "stored_car" => resolve_stored_car(save, address, parts).map(Some),
        _ => Ok(None),
    };
}

fn resolve_garage(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    let second = parts.get(1).copied().unwrap_or("");
    if let Some((offset, kind)) = lookup(&TOP_FIELDS, second)
    {
        return field(save, address, BLOCK, offset, kind, 0);
    }
    let garage = address_index(parts, 1)?;
    if garage >= GARAGE_CAPACITY
    {
        return Err(AppError::Usage(format!(
            "garage {garage} does not exist; block 3 holds {GARAGE_CAPACITY}"
        )));
    }
    if parts.get(2).copied() == Some("car")
    {
        let car_slot = address_index(parts, 3)?;
        if car_slot >= CARS_PER_GARAGE
        {
            return Err(AppError::Usage(format!(
                "car slot {car_slot} is not 0..{}",
                CARS_PER_GARAGE.saturating_sub(1)
            )));
        }
        let linear = car_slot
            .checked_mul(CAR_GARAGES)
            .and_then(|base| base.checked_add(garage))
            .ok_or_else(|| AppError::Usage("stored car index overflows".to_string()))?;
        return resolve_car(save, address, linear, parts, 4);
    }
    let base = garage
        .checked_mul(GARAGE_BYTES)
        .and_then(|offset| offset.checked_add(GARAGES_OFFSET))
        .ok_or_else(|| AppError::Usage("garage offset overflows".to_string()))?;
    if base.saturating_add(GARAGE_BYTES) > save.payload(BLOCK).len()
    {
        return Err(AppError::Usage(format!(
            "garage {garage} lies past block 3's payload"
        )));
    }
    let name = parts.get(2).copied().unwrap_or("");
    if name == "name"
    {
        return field(save, address, BLOCK, base.saturating_add(GARAGE_NAME_OFFSET), FieldKind::Text, 8);
    }
    if name == "original_type"
    {
        return field(save, address, BLOCK, base.saturating_add(GARAGE_ORIGINAL_TYPE_OFFSET), FieldKind::U16, 0);
    }
    return resolve_table_field(save, address, BLOCK, base, &GARAGE_FIELDS, name);
}

fn resolve_stored_car(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    let index = address_index(parts, 1)?;
    return resolve_car(save, address, index, parts, 2);
}

fn resolve_car(
    save: &SaSaveFile,
    address: &str,
    linear: usize,
    parts: &[&str],
    subfield: usize,
) -> Result<ResolvedField, AppError>
{
    let Some(base) = array_base(save, BLOCK, linear, CAR_CAPACITY, CAR_BYTES, 0x27) else {
        return Err(AppError::Usage(format!(
            "stored car {linear} does not exist; block 3 holds {CAR_CAPACITY}"
        )));
    };
    let name = parts.get(subfield).copied().unwrap_or("");
    if name == "mod"
    {
        let which = address_index(parts, subfield.saturating_add(1))?;
        if which >= CAR_MODS
        {
            return Err(AppError::Usage(format!(
                "vehicle mod {which} is not 0..{}",
                CAR_MODS.saturating_sub(1)
            )));
        }
        let offset = base
            .saturating_add(CAR_MODS_OFFSET)
            .saturating_add(which.saturating_mul(2));
        return field(save, address, BLOCK, offset, FieldKind::U16, 0);
    }
    if let Some((offset, kind)) = lookup(&CAR_FIELDS, name)
    {
        return field(save, address, BLOCK, base.saturating_add(offset), kind, 0);
    }
    return resolve_table_field(save, address, BLOCK, base, &CAR_ROTATION, name);
}

/// Every named address this family contributes to the dump/diff/UI listing.
pub fn enumerate(save: &SaSaveFile, out: &mut Vec<String>)
{
    let _ = save;
    for (name, _, _) in TOP_FIELDS
    {
        out.push(format!("garage.{name}"));
    }
    for garage in 0..GARAGE_CAPACITY
    {
        for (name, _, _) in GARAGE_FIELDS
        {
            out.push(format!("garage.{garage}.{name}"));
        }
        out.push(format!("garage.{garage}.name"));
        out.push(format!("garage.{garage}.original_type"));
    }
    for linear in 0..CAR_CAPACITY
    {
        for (name, _, _) in CAR_FIELDS
        {
            out.push(format!("stored_car.{linear}.{name}"));
        }
        for (name, _, _) in CAR_ROTATION
        {
            out.push(format!("stored_car.{linear}.{name}"));
        }
        for which in 0..CAR_MODS
        {
            out.push(format!("stored_car.{linear}.mod.{which}"));
        }
    }
}
