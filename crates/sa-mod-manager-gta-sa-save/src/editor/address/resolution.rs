//! Resolving a named or raw address against a save's block table.

use super::super::families;
use super::super::garages;
use super::super::layout::{SaSaveFile, read_u32};
use super::super::world;
use super::{AppError, ResolvedField, FieldKind};

pub(super) fn block_payload_start(save: &SaSaveFile, block: usize) -> Option<usize>
{
    return save.blocks.get(block).map(|entry| entry.payload_offset);
}

pub(super) fn unknown(address: &str) -> AppError
{
    return AppError::Usage(format!("unknown save address `{address}`"));
}

pub(super) fn index(parts: &[&str], position: usize) -> Result<usize, AppError>
{
    let value = parts.get(position).ok_or_else(|| unknown(""))?;
    return value
        .parse::<usize>()
        .map_err(|_| AppError::Usage(format!("`{value}` is not an index in a save address")));
}

/// An address as this module reads it. The package's save layout and checklist
/// write an index in brackets (`pickup[45].type`), and either spelling names the
/// same field.
fn dotted(address: &str) -> String
{
    return address.replace('[', ".").replace(']', "");
}

/// The offset of a raw address, `block.16.u32.148` or `block.16.u32.0x94`.
fn raw_offset(parts: &[&str]) -> Option<usize>
{
    let written = *parts.get(3)?;
    return match written.strip_prefix("0x")
    {
        Some(hex) => usize::from_str_radix(hex, 16).ok(),
        None => written.parse().ok(),
    };
}

/// Resolve a named or raw address against the save's block table.
pub fn resolve(save: &SaSaveFile, address: &str) -> Result<ResolvedField, AppError>
{
    let dotted = dotted(address);
    let parts: Vec<&str> = dotted.split('.').collect();
    let head = *parts.first().ok_or_else(|| unknown(address))?;
    let payload = |block: usize| -> Result<usize, AppError> {
        return block_payload_start(save, block)
            .ok_or_else(|| AppError::Usage(format!("the save has no block {block}")));
    };
    let named = |block: usize, offset: usize, kind: FieldKind, text_len: usize| -> Result<ResolvedField, AppError> {
        let base = payload(block)?;
        return Ok(ResolvedField {
            address: address.to_string(),
            block,
            offset: base.saturating_add(offset),
            kind,
            text_len,
        });
    };
    let second = parts.get(1).copied().unwrap_or("");
    let third = parts.get(2).copied().unwrap_or("");
    match head
    {
        "header" =>
        {
            let (offset, kind, len) = match second
            {
                "version" => (0, FieldKind::U32, 0),
                "name" => (4, FieldKind::Text, 100),
                "hour" => (0x86, FieldKind::U8, 0),
                "minute" => (0x87, FieldKind::U8, 0),
                "month" => (0x84, FieldKind::U8, 0),
                "day" => (0x85, FieldKind::U8, 0),
                "weather" => (0xAA, FieldKind::U16, 0),
                "previous_weather" => (0xA8, FieldKind::U16, 0),
                "forced_weather" => (0xAC, FieldKind::U16, 0),
                "weather_interpolation" => (0xB0, FieldKind::U32, 0),
                "weather_type" => (0xB4, FieldKind::U32, 0),
                "rain" => (0xB8, FieldKind::F32, 0),
                "vehicle_camera" => (0xBC, FieldKind::U32, 0),
                "onfoot_camera" => (0xC0, FieldKind::U32, 0),
                "interior" => (0xC4, FieldKind::U32, 0),
                "extra_color" => (0xCC, FieldKind::U32, 0),
                "extra_color_toggle" => (0xD0, FieldKind::Bool, 0),
                "extra_color_interpolation" => (0xD4, FieldKind::F32, 0),
                "extra_color_weather" => (0xD8, FieldKind::U32, 0),
                "water_configuration" => (0xDC, FieldKind::U32, 0),
                "is_french" => (0xEC, FieldKind::Bool, 0),
                "is_german" => (0xED, FieldKind::Bool, 0),
                "censor_flag" => (0xEE, FieldKind::U8, 0),
                "system_year" => (0x11E, FieldKind::U16, 0),
                "system_month" => (0x120, FieldKind::U16, 0),
                "system_day_of_week" => (0x122, FieldKind::U16, 0),
                "system_day" => (0x124, FieldKind::U16, 0),
                "system_hour" => (0x126, FieldKind::U16, 0),
                "system_minute" => (0x128, FieldKind::U16, 0),
                "system_second" => (0x12A, FieldKind::U16, 0),
                "system_millisecond" => (0x12C, FieldKind::U16, 0),
                "target_marker_handle" => (0x130, FieldKind::U32, 0),
                "vehicle_steal_help_shown" => (0x134, FieldKind::Bool, 0),
                "taxis_have_nitro" => (0x135, FieldKind::Bool, 0),
                "prostitutes_pay" => (0x136, FieldKind::Bool, 0),
                "game_speed" => (0x98, FieldKind::F32, 0),
                "max_wanted_level" => (0xE4, FieldKind::U32, 0),
                "riot_mode" => (0xE0, FieldKind::Bool, 0),
                "has_cheated" => (0x90, FieldKind::Bool, 0),
                "money_drop" => (0xEE, FieldKind::Bool, 0),
                "in_game_minute_ms" => (0x7C, FieldKind::U32, 0),
                "weather_timer" => (0x80, FieldKind::U32, 0),
                "global_timer" => (0x94, FieldKind::U32, 0),
                "frames" => (0xA4, FieldKind::U32, 0),
                _ => return Err(unknown(address)),
            };
            return named(0, offset, kind, len);
        }
        "script" =>
        {
            let base = payload(1)?;
            let globals = read_u32(&save.bytes, base).unwrap_or_default() as usize;
            let section = base.saturating_add(4).saturating_add(globals);
            let section_u32 = |offset: usize| -> usize {
                return section.saturating_add(offset).saturating_sub(base);
            };
            return match second
            {
                "scm_size" => named(1, section_u32(0x8F2), FieldKind::U32, 0),
                "max_mission_size" => named(1, section_u32(0x8F6), FieldKind::U32, 0),
                "mission_count" => named(1, section_u32(0x8FA), FieldKind::U32, 0),
                "highest_mission_local" => named(1, section_u32(0x8FE), FieldKind::U32, 0),
                "thread_count" => named(1, section_u32(0x902), FieldKind::U32, 0),
                "on_mission_flag_offset" => named(1, section_u32(0x578), FieldKind::U32, 0),
                "last_mission_passed_time" => named(1, section_u32(0x57C), FieldKind::U32, 0),
                "thread" =>
                {
                    let which = index(&parts, 2)?;
                    let count = read_u32(&save.bytes, section_u32(0x902))
                        .unwrap_or_default() as usize;
                    if which >= count
                    {
                        return Err(AppError::Usage(format!(
                            "thread {which} does not exist; the save holds {count}"
                        )));
                    }
                    let thread = 4usize
                        .saturating_add(globals)
                        .saturating_add(0x906)
                        .saturating_add(which.saturating_mul(0x106));
                    let (offset, kind, len) = match parts.get(3).copied().unwrap_or("")
                    {
                        "handle" => (0x00, FieldKind::U16, 0),
                        "name" => (0x0A, FieldKind::Text, 8),
                        "base" => (0x12, FieldKind::U32, 0),
                        "ip" => (0x16, FieldKind::U32, 0),
                        "active" => (0xC6, FieldKind::Bool, 0),
                        "if_result" => (0xC7, FieldKind::Bool, 0),
                        "mission_cleanup" => (0xC8, FieldKind::Bool, 0),
                        "is_external" => (0xC9, FieldKind::Bool, 0),
                        "overrides_text_box" => (0xCA, FieldKind::Bool, 0),
                        "attach_type" => (0xCB, FieldKind::U8, 0),
                        "wakeup_time" => (0xCE, FieldKind::U32, 0),
                        "is_mission" => (0xDE, FieldKind::Bool, 0),
                        _ => return Err(unknown(address)),
                    };
                    return named(1, thread.saturating_add(offset), kind, len);
                }
                "global" =>
                {
                    let which = index(&parts, 2)?;
                    if which.saturating_mul(4).saturating_add(4) > globals
                    {
                        return Err(AppError::Usage(format!(
                            "global {which} lies past the {globals} global byte(s)"
                        )));
                    }
                    return named(1, 4usize.saturating_add(which.saturating_mul(4)), FieldKind::U32, 0);
                }
                _ => Err(unknown(address)),
            };
        }
        "player" =>
        {
            let which = index(&parts, 1)?;
            let base = payload(2)?;
            let count = read_u32(&save.bytes, base).unwrap_or_default() as usize;
            if which >= count
            {
                return Err(AppError::Usage(format!(
                    "player {which} does not exist; the save holds {count}"
                )));
            }
            let player = 4usize
                .saturating_add(which.saturating_mul(0x224));
            return match third
            {
                "handle" => named(2, player, FieldKind::U32, 0),
                "model" => named(2, player.saturating_add(4), FieldKind::U32, 0),
                "ped_type" => named(2, player.saturating_add(8), FieldKind::U32, 0),
                "x" => named(2, player.saturating_add(0x10), FieldKind::F32, 0),
                "y" => named(2, player.saturating_add(0x14), FieldKind::F32, 0),
                "z" => named(2, player.saturating_add(0x18), FieldKind::F32, 0),
                "ped_ref" => named(2, player.saturating_add(0x190), FieldKind::U8, 0),
                "current_weapon_slot" => named(2, player.saturating_add(0x191), FieldKind::U8, 0),
                "fighting_style" => named(2, player.saturating_add(0x198), FieldKind::U8, 0),
                "health" => named(2, player.saturating_add(0x1C), FieldKind::F32, 0),
                "armor" => named(2, player.saturating_add(0x20), FieldKind::F32, 0),
                "wanted_level" => named(2, player.saturating_add(0x1A4), FieldKind::U8, 0),
                "chaos" => named(2, player.saturating_add(0x1A0), FieldKind::U32, 0),
                "weapon" =>
                {
                    let slot = index(&parts, 3)?;
                    if slot >= 13
                    {
                        return Err(AppError::Usage(format!("weapon slot {slot} is not 0..12")));
                    }
                    let weapon = player
                        .saturating_add(0x24)
                        .saturating_add(slot.saturating_mul(0x1C));
                    return match parts.get(4).copied().unwrap_or("") {
                        "type" => named(2, weapon, FieldKind::U32, 0),
                        "ammo" => named(2, weapon.saturating_add(0x0C), FieldKind::U32, 0),
                        _ => Err(unknown(address)),
                    };
                }
                _ => Err(unknown(address)),
            };
        }
        "player_info" =>
        {
            let (offset, kind) = match second
            {
                "money" => (4, FieldKind::I32),
                "money_on_screen" => (0x10, FieldKind::U32),
                "hidden_packages_left" => (0x18, FieldKind::U32),
                "hidden_packages_total" => (0x1C, FieldKind::U32),
                "wasted_or_busted" => (0x0A, FieldKind::Bool),
                "infinite_run" => (0x20, FieldKind::Bool),
                "fast_reload" => (0x21, FieldKind::Bool),
                "fireproof" => (0x22, FieldKind::Bool),
                "max_health" => (0x23, FieldKind::U8),
                "max_armor" => (0x24, FieldKind::U8),
                "free_busted" => (0x25, FieldKind::Bool),
                "free_wasted" => (0x26, FieldKind::Bool),
                "driveby" => (0x27, FieldKind::Bool),
                _ => return Err(unknown(address)),
            };
            return named(15, offset, kind, 0);
        }
        "stats" =>
        {
            let which = index(&parts, 2)?;
            let base = payload(16)?;
            let count = read_u32(&save.bytes, base).unwrap_or_default() as usize;
            let (value, limit, kind) = match second
            {
                "float" => (0usize, 82usize, FieldKind::F32),
                "int" => (0x148, 223, FieldKind::U32),
                "peds_killed" => (0x4C4, 32, FieldKind::U32),
                "radio_plays" => (0x54C, 14, FieldKind::U32),
                "mission_attempts" => (0x584, 100, FieldKind::U32),
                "stat_message" => (0x714, 128, FieldKind::U8),
                _ => return Err(unknown(address)),
            };
            let _ = count;
            if which >= limit
            {
                return Err(AppError::Usage(format!(
                    "{second} stat {which} is not 0..{}",
                    limit.saturating_sub(1)
                )));
            }
            return named(16, value.saturating_add(which.saturating_mul(kind.width(0))), kind, 0);
        }
        "stats_last_mission" =>
        {
            let _ = second;
            return named(16, 0x544, FieldKind::Text, 8);
        }
        "tags" =>
        {
            let base = payload(20)?;
            if second == "count"
            {
                return named(20, 0, FieldKind::U32, 0);
            }
            let count = read_u32(&save.bytes, base).unwrap_or_default() as usize;
            let which = index(&parts, 1)?;
            if which >= count
            {
                return Err(AppError::Usage(format!(
                    "tag {which} does not exist; the save holds {count}"
                )));
            }
            return named(20, 4usize.saturating_add(which), FieldKind::U8, 0);
        }
        "gang_wars" =>
        {
            let (offset, kind) = match second
            {
                "enabled" => (4, FieldKind::Bool),
                "stage" => (8, FieldKind::U32),
                "last_stage_time" => (0x0C, FieldKind::U32),
                "warzone_pop_index" => (0x10, FieldKind::U32),
                "warzone_info_index" => (0x14, FieldKind::U32),
                "x" => (0x18, FieldKind::F32),
                "y" => (0x1C, FieldKind::F32),
                "z" => (0x20, FieldKind::F32),
                "attack_gang" => (0x24, FieldKind::U32),
                "second_gang" => (0x28, FieldKind::U32),
                "strength" => (0x2C, FieldKind::U32),
                "unknown_time" => (0x30, FieldKind::U32),
                "hood_attack_stage" => (0x34, FieldKind::U32),
                "next_attack_timer" => (0x38, FieldKind::F32),
                "warzone_center_x" => (0x3C, FieldKind::F32),
                "warzone_center_y" => (0x40, FieldKind::F32),
                "warzone_center_z" => (0x44, FieldKind::F32),
                "hood_attack_timeout" => (0x48, FieldKind::U32),
                "hood_attack_marker" => (0x4C, FieldKind::U32),
                "unknown_byte" => (0x50, FieldKind::U8),
                "previous_territories" => (0x54, FieldKind::F32),
                "current_territories" => (0x58, FieldKind::F32),
                _ => return Err(unknown(address)),
            };
            return named(23, offset, kind, 0);
        }
        "stunt_jump" =>
        {
            if second == "count"
            {
                return named(24, 0, FieldKind::U32, 0);
            }
            let which = index(&parts, 1)?;
            let base = payload(24)?;
            let count = read_u32(&save.bytes, base).unwrap_or_default() as usize;
            if which >= count
            {
                return Err(AppError::Usage(format!(
                    "stunt jump {which} does not exist; the save holds {count}"
                )));
            }
            let jump = 4usize.saturating_add(which.saturating_mul(0x44));
            let (field, kind) = match third
            {
                "completed" => (0x40, FieldKind::Bool),
                "found" => (0x41, FieldKind::Bool),
                "reward" => (0x3C, FieldKind::I32),
                _ => return Err(unknown(address)),
            };
            return named(24, jump.saturating_add(field), kind, 0);
        }
        "block" =>
        {
            let which = index(&parts, 1)?;
            let Some(entry) = save.blocks.get(which) else {
                return Err(AppError::Usage(format!("the save has no block {which}")));
            };
            let kind = FieldKind::parse(third).ok_or_else(|| unknown(address))?;
            let raw_offset = raw_offset(&parts).ok_or_else(|| unknown(address))?;
            let text_len = if kind == FieldKind::Text
            {
                index(&parts, 4)?
            }
            else
            {
                0
            };
            if raw_offset.saturating_add(kind.width(text_len)) > entry.length
            {
                return Err(AppError::Usage(format!(
                    "offset {raw_offset:#x} lies past block {which}'s {} byte(s)",
                    entry.length
                )));
            }
            return Ok(ResolvedField {
                address: address.to_string(),
                block: which,
                offset: entry.payload_offset.saturating_add(raw_offset),
                kind,
                text_len,
            });
        }
        _ =>
        {
            if let Some(found) = garages::resolve(save, address, &parts)?
            {
                return Ok(found);
            }
            if let Some(found) = world::resolve(save, address, &parts)?
            {
                return Ok(found);
            }
            if let Some(found) = families::resolve(save, address, &parts)?
            {
                return Ok(found);
            }
            return Err(unknown(address));
        }
    }
}
