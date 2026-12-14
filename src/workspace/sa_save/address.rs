//! Address resolution for save fields: turns a stable address string into a
//! byte range and a value kind, and enumerates the named fields.
//!
//! Addresses are either a named typed field (`player_info.money`,
//! `stats.int.12`, `tags.3`) or a raw view into a block (`block.16.u32.148`).
//! Named fields validate indices and ranges; raw views are bounds-checked
//! against the located block payload.

use crate::prelude::*;

use super::layout::{SaSaveFile, read_f32, read_u16, read_u32};

/// The value representation of one addressable field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) enum FieldKind
{
    U8,
    U16,
    U32,
    I32,
    F32,
    Bool,
    Text,
}

impl FieldKind
{
    fn parse(text: &str) -> Option<Self>
    {
        return match text
        {
            "u8" => Some(Self::U8),
            "u16" => Some(Self::U16),
            "u32" => Some(Self::U32),
            "i32" => Some(Self::I32),
            "f32" => Some(Self::F32),
            "bool" => Some(Self::Bool),
            "text" => Some(Self::Text),
            _ => None,
        };
    }

    fn width(self, text_len: usize) -> usize
    {
        return match self
        {
            Self::U8 | Self::Bool => 1,
            Self::U16 => 2,
            Self::U32 | Self::I32 | Self::F32 => 4,
            Self::Text => text_len,
        };
    }
}

/// A resolved field in a concrete save.
#[derive(Clone, Debug)]
pub(crate) struct ResolvedField
{
    pub(crate) address: String,
    pub(crate) block: usize,
    pub(crate) offset: usize,
    pub(crate) kind: FieldKind,
    pub(crate) text_len: usize,
}

impl ResolvedField
{
    pub(crate) fn read(&self, bytes: &[u8]) -> Option<String>
    {
        return match self.kind
        {
            FieldKind::U8 => bytes.get(self.offset).map(|value| value.to_string()),
            FieldKind::U16 => read_u16(bytes, self.offset).map(|value| value.to_string()),
            FieldKind::U32 => read_u32(bytes, self.offset).map(|value| value.to_string()),
            FieldKind::I32 => read_u32(bytes, self.offset).map(|value| (value as i32).to_string()),
            FieldKind::F32 => read_f32(bytes, self.offset).map(|value| value.to_string()),
            FieldKind::Bool =>
            {
                bytes.get(self.offset).map(|value| (*value != 0).to_string())
            }
            FieldKind::Text =>
            {
                let raw = bytes.get(self.offset..self.offset.saturating_add(self.text_len))?;
                let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
                Some(String::from_utf8_lossy(raw.get(..end)?).trim().to_string())
            }
        };
    }

    /// Parse and write a value; returns the previous display text.
    pub(crate) fn write(&self, bytes: &mut [u8], text: &str) -> Result<String, AppError>
    {
        let old = self.read(bytes).unwrap_or_default();
        let range = self.offset..self.offset.saturating_add(self.kind.width(self.text_len));
        let Some(slot) = bytes.get_mut(range) else {
            return Err(AppError::Usage(format!(
                "address {} lies outside the save",
                self.address
            )));
        };
        match self.kind
        {
            FieldKind::U8 =>
            {
                let value = text.parse::<u8>().map_err(|err| {
                    AppError::Usage(format!("{} needs a u8: {err}", self.address))
                })?;
                slot.copy_from_slice(&[value]);
            }
            FieldKind::U16 =>
            {
                let value = text.parse::<u16>().map_err(|err| {
                    AppError::Usage(format!("{} needs a u16: {err}", self.address))
                })?;
                slot.copy_from_slice(&value.to_le_bytes());
            }
            FieldKind::U32 =>
            {
                let value = text.parse::<u32>().map_err(|err| {
                    AppError::Usage(format!("{} needs a u32: {err}", self.address))
                })?;
                slot.copy_from_slice(&value.to_le_bytes());
            }
            FieldKind::I32 =>
            {
                let value = text.parse::<i32>().map_err(|err| {
                    AppError::Usage(format!("{} needs an i32: {err}", self.address))
                })?;
                slot.copy_from_slice(&value.to_le_bytes());
            }
            FieldKind::F32 =>
            {
                let value = text.parse::<f32>().map_err(|err| {
                    AppError::Usage(format!("{} needs a number: {err}", self.address))
                })?;
                slot.copy_from_slice(&value.to_le_bytes());
            }
            FieldKind::Bool =>
            {
                let value = match text
                {
                    "true" | "1" => 1u8,
                    "false" | "0" => 0u8,
                    _ => {
                        return Err(AppError::Usage(format!(
                            "{} needs true, false, 1 or 0",
                            self.address
                        )));
                    }
                };
                slot.copy_from_slice(&[value]);
            }
            FieldKind::Text =>
            {
                let value = text.as_bytes();
                if value.len() >= slot.len()
                {
                    return Err(AppError::Usage(format!(
                        "{} holds at most {} byte(s); the value is {} byte(s)",
                        self.address,
                        slot.len().saturating_sub(1),
                        value.len()
                    )));
                }
                slot.fill(0);
                if let Some(destination) = slot.get_mut(..value.len())
                {
                    destination.copy_from_slice(value);
                }
            }
        }
        return Ok(old);
    }
}

fn block_payload_start(save: &SaSaveFile, block: usize) -> Option<usize>
{
    return save.blocks.get(block).map(|entry| entry.payload_offset);
}

fn unknown(address: &str) -> AppError
{
    return AppError::Usage(format!("unknown save address `{address}`"));
}

fn index(parts: &[&str], position: usize) -> Result<usize, AppError>
{
    let value = parts.get(position).ok_or_else(|| unknown(""))?;
    return value
        .parse::<usize>()
        .map_err(|_| AppError::Usage(format!("`{value}` is not an index in a save address")));
}

/// Resolve a named or raw address against the save's block table.
pub(crate) fn resolve(save: &SaSaveFile, address: &str) -> Result<ResolvedField, AppError>
{
    let parts: Vec<&str> = address.split('.').collect();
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
                "mission_count" => named(1, section_u32(0x8FA), FieldKind::U32, 0),
                "thread_count" => named(1, section_u32(0x902), FieldKind::U32, 0),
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
                "attack_gang" => (0x24, FieldKind::U32),
                "second_gang" => (0x28, FieldKind::U32),
                "strength" => (0x2C, FieldKind::U32),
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
            let raw_offset = parts
                .get(3)
                .copied()
                .unwrap_or("")
                .strip_prefix("0x")
                .and_then(|hex| usize::from_str_radix(hex, 16).ok())
                .or_else(|| third.parse::<usize>().ok())
                .ok_or_else(|| unknown(address))?;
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
        _ => return Err(unknown(address)),
    }
}

/// A named field for dump/diff listing: address and value display.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct FieldEntry
{
    pub(crate) address: String,
    pub(crate) value: String,
}

fn push_field(save: &SaSaveFile, out: &mut Vec<FieldEntry>, address: &str)
{
    if let Ok(field) = resolve(save, address)
        && let Some(value) = field.read(&save.bytes)
    {
        out.push(FieldEntry { address: address.to_string(), value });
    }
}

/// Every named editable field with its current value.
pub(crate) fn enumerate(save: &SaSaveFile) -> Vec<FieldEntry>
{
    let mut out = Vec::new();
    for name in [
        "version", "name", "hour", "minute", "month", "day", "weather", "game_speed",
        "max_wanted_level", "riot_mode", "has_cheated", "money_drop", "in_game_minute_ms",
        "weather_timer", "global_timer", "frames",
    ]
    {
        push_field(save, &mut out, &format!("header.{name}"));
    }
    for name in ["scm_size", "mission_count", "thread_count"]
    {
        push_field(save, &mut out, &format!("script.{name}"));
    }
    let players = read_u32(save.payload(2), 0).unwrap_or_default();
    for which in 0..players
    {
        for name in ["handle", "model", "health", "armor", "wanted_level", "chaos"]
        {
            push_field(save, &mut out, &format!("player.{which}.{name}"));
        }
        for slot in 0..13
        {
            push_field(save, &mut out, &format!("player.{which}.weapon.{slot}.type"));
            push_field(save, &mut out, &format!("player.{which}.weapon.{slot}.ammo"));
        }
    }
    for name in [
        "money", "money_on_screen", "wasted_or_busted", "infinite_run", "fast_reload",
        "fireproof", "max_health", "max_armor", "free_busted", "free_wasted", "driveby",
    ]
    {
        push_field(save, &mut out, &format!("player_info.{name}"));
    }
    for (prefix, count) in [
        ("stats.float", 82usize),
        ("stats.int", 223),
        ("stats.peds_killed", 32),
        ("stats.radio_plays", 14),
        ("stats.mission_attempts", 100),
        ("stats.stat_message", 128),
    ]
    {
        for which in 0..count
        {
            push_field(save, &mut out, &format!("{prefix}.{which}"));
        }
    }
    push_field(save, &mut out, "stats_last_mission");
    push_field(save, &mut out, "tags.count");
    let tags = read_u32(save.payload(20), 0).unwrap_or_default();
    for which in 0..tags
    {
        push_field(save, &mut out, &format!("tags.{which}"));
    }
    let globals = read_u32(save.payload(1), 0).unwrap_or_default() / 4;
    for which in 0..globals
    {
        push_field(save, &mut out, &format!("script.global.{which}"));
    }
    for name in [
        "enabled", "stage", "attack_gang", "second_gang", "strength",
        "previous_territories", "current_territories",
    ]
    {
        push_field(save, &mut out, &format!("gang_wars.{name}"));
    }
    push_field(save, &mut out, "stunt_jump.count");
    let jumps = read_u32(save.payload(24), 0).unwrap_or_default();
    for which in 0..jumps
    {
        for name in ["completed", "found", "reward"]
        {
            push_field(save, &mut out, &format!("stunt_jump.{which}.{name}"));
        }
    }
    return out;
}
