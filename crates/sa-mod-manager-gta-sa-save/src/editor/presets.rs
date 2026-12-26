//! Named preset operations for state reproduction.
//!
//! Every preset expands to explicit address writes derived from the save's
//! current structure (player count, tag count, stunt-jump count) and is then
//! applied through the ordinary edit engine, so validation, the backup,
//! checksum refresh and the round-trip check all hold.

use crate::prelude::*;

use super::layout::{SaSaveFile, read_u32};

/// One preset name and what it writes.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct PresetInfo
{
    pub name: &'static str,
    pub description: &'static str,
}

/// Every preset offered to the CLI and UI.
pub const PRESETS: [PresetInfo; 7] = [
    PresetInfo {
        name: "tags-complete",
        description: "paint every gang tag to full alpha (255)",
    },
    PresetInfo {
        name: "tags-clear",
        description: "reset every gang tag alpha to zero",
    },
    PresetInfo {
        name: "money-rich",
        description: "set player_info.money to $999,999,999",
    },
    PresetInfo {
        name: "wanted-clear",
        description: "clear wanted level and chaos for every player",
    },
    PresetInfo {
        name: "health-armor",
        description: "set every player's health to 200 and armor to 100",
    },
    PresetInfo {
        name: "weapons-loadout",
        description: "give every player a weapon with ammunition in each of the slots 1 to 8",
    },
    PresetInfo {
        name: "stunt-jumps-complete",
        description: "mark every stunt jump completed and found",
    },
];

/// The standard loadout: `(slot, weapon type, ammo)`. The game finds a weapon by
/// the slot of its kind: 0 holds the fists, 1 melee, 2 pistols, 3 shotguns,
/// 4 sub-machine guns, 5 assault rifles, 6 rifles, 7 heavy weapons, 8 thrown
/// ones. The slots after those (camera, gifts, parachute, detonator) keep what
/// the save has.
const WEAPON_LOADOUT: [(usize, u32, u32); 8] = [
    (1, 5, 1),
    (2, 24, 500),
    (3, 27, 500),
    (4, 29, 500),
    (5, 31, 500),
    (6, 34, 500),
    (7, 35, 500),
    (8, 16, 50),
];

/// List the presets with their descriptions.
pub fn preset_list() -> &'static [PresetInfo]
{
    return &PRESETS;
}

/// Expand one preset into explicit `(address, value)` edits for this save.
pub fn preset_edits(save: &SaSaveFile, name: &str) -> Result<Vec<(String, String)>, AppError>
{
    let edits = match name
    {
        "tags-complete" => tag_edits(save, "255")?,
        "tags-clear" => tag_edits(save, "0")?,
        "money-rich" => vec![("player_info.money".to_string(), "999999999".to_string())],
        "wanted-clear" => player_edits(save, |which, edits| {
            edits.push((format!("player.{which}.wanted_level"), "0".to_string()));
            edits.push((format!("player.{which}.chaos"), "0".to_string()));
        })?,
        "health-armor" => player_edits(save, |which, edits| {
            edits.push((format!("player.{which}.health"), "200".to_string()));
            edits.push((format!("player.{which}.armor"), "100".to_string()));
        })?,
        "weapons-loadout" => player_edits(save, |which, edits| {
            for (slot, weapon, ammo) in WEAPON_LOADOUT
            {
                edits.push((
                    format!("player.{which}.weapon.{slot}.type"),
                    weapon.to_string(),
                ));
                edits.push((
                    format!("player.{which}.weapon.{slot}.ammo"),
                    ammo.to_string(),
                ));
            }
        })?,
        "stunt-jumps-complete" => stunt_jump_edits(save)?,
        other =>
        {
            let names: Vec<&str> = PRESETS.iter().map(|preset| preset.name).collect();
            return Err(AppError::Usage(format!(
                "unknown preset `{other}`; known presets: {}",
                names.join(", ")
            )));
        }
    };
    if edits.is_empty()
    {
        return Err(AppError::Usage(format!(
            "preset `{name}` has no fields to write in this save"
        )));
    }
    return Ok(edits);
}

fn tag_edits(save: &SaSaveFile, value: &str) -> Result<Vec<(String, String)>, AppError>
{
    let count = read_u32(save.payload(20), 0).unwrap_or_default();
    let mut edits = Vec::new();
    for which in 0..count
    {
        edits.push((format!("tags.{which}"), value.to_string()));
    }
    return Ok(edits);
}

fn player_edits(
    save: &SaSaveFile,
    mut push: impl FnMut(usize, &mut Vec<(String, String)>),
) -> Result<Vec<(String, String)>, AppError>
{
    let players = read_u32(save.payload(2), 0).unwrap_or_default();
    let mut edits = Vec::new();
    for which in 0..players as usize
    {
        push(which, &mut edits);
    }
    return Ok(edits);
}

fn stunt_jump_edits(save: &SaSaveFile) -> Result<Vec<(String, String)>, AppError>
{
    let count = read_u32(save.payload(24), 0).unwrap_or_default();
    let mut edits = Vec::new();
    for which in 0..count as usize
    {
        edits.push((format!("stunt_jump.{which}.completed"), "true".to_string()));
        edits.push((format!("stunt_jump.{which}.found"), "true".to_string()));
    }
    return Ok(edits);
}
