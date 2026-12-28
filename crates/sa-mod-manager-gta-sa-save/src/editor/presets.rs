//! Named preset operations for state reproduction.
//!
//! Every preset expands to explicit address writes derived from the save's
//! current structure (player count, tag count, stunt-jump count) and is then
//! applied through the ordinary edit engine, so validation, the backup,
//! checksum refresh and the round-trip check all hold.

use crate::prelude::*;

use super::address::resolve;
use super::layout::{SaSaveFile, read_u32};
use super::world::PICKUP_CAPACITY;

/// One preset name and what it writes.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct PresetInfo
{
    pub name: &'static str,
    pub description: &'static str,
}

/// Every preset offered to the CLI and UI.
pub const PRESETS: [PresetInfo; 10] = [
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
        description: "fill up every player's health and armor, as far as the bars of this save go",
    },
    PresetInfo {
        name: "weapons-loadout",
        description: "put a weapon in each empty slot from 1 to 8 of every player, and fill up the ammunition of the others",
    },
    PresetInfo {
        name: "stunt-jumps-complete",
        description: "mark every stunt jump completed and found, and count them",
    },
    PresetInfo {
        name: "snapshots-complete",
        description: "take every snapshot that is still to be photographed, and count them",
    },
    PresetInfo {
        name: "horseshoes-complete",
        description: "take every horseshoe that is still to be found, and count them",
    },
    PresetInfo {
        name: "oysters-complete",
        description: "take every oyster that is still to be found, and count them",
    },
];

/// The pickups of one collection: the kind and the model they have while they
/// are still there, and the integer statistic that counts the ones taken. The
/// game gives the reward for a full collection itself when it next checks.
struct Collection
{
    kind: u8,
    model: u16,
    count: usize,
}

const SNAPSHOTS: Collection = Collection { kind: 20, model: 1253, count: 111 };
const HORSESHOES: Collection = Collection { kind: 3, model: 954, count: 121 };
const OYSTERS: Collection = Collection { kind: 3, model: 953, count: 123 };

/// The flags of a pickup that was taken, as the game leaves them.
const TAKEN_FLAGS: &str = "9";

/// The integer statistics that count the stunt jumps found and done.
const JUMPS_FOUND: usize = 24;
const JUMPS_DONE: usize = 25;

/// The standard loadout: `(slot, weapon type, ammo)`. The game finds a weapon by
/// the slot of its kind: 0 holds the fists, 1 melee, 2 pistols, 3 shotguns,
/// 4 sub-machine guns, 5 assault rifles, 6 rifles, 7 heavy weapons, 8 thrown
/// ones. The slots after those (camera, gifts, parachute, detonator) keep what
/// the save has.
/// A weapon already in a slot stays, and so does more ammunition than this.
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

/// The weapon kind of an empty slot, which is also that of bare fists.
const NO_WEAPON: &str = "0";

/// List the presets with their descriptions.
pub fn preset_list() -> &'static [PresetInfo]
{
    return &PRESETS;
}

/// Expand one preset into explicit `(address, value)` edits for this save. One
/// that finds nothing left to do, such as a collection that is complete, has none.
pub fn preset_edits(save: &SaSaveFile, name: &str) -> Result<Vec<(String, String)>, AppError>
{
    let edits = match name
    {
        "tags-complete" => tag_edits(save, "255")?,
        "tags-clear" => tag_edits(save, "0")?,
        "money-rich" => vec![at_least(save, "player_info.money".to_string(), 999_999_999)?],
        "wanted-clear" => player_edits(save, |which, edits| {
            edits.push((format!("player.{which}.wanted_level"), "0".to_string()));
            edits.push((format!("player.{which}.chaos"), "0".to_string()));
            return Ok(());
        })?,
        "health-armor" =>
        {
            // The missions of the paramedic and the vigilante make the bars longer.
            let (health, armor) = (read_number(save, "player_info.max_health")?, read_number(save, "player_info.max_armor")?);
            player_edits(save, |which, edits| {
                edits.push(at_least(save, format!("player.{which}.health"), health)?);
                edits.push(at_least(save, format!("player.{which}.armor"), armor)?);
                return Ok(());
            })?
        }
        "weapons-loadout" => player_edits(save, |which, edits| {
            for (slot, weapon, ammo) in WEAPON_LOADOUT
            {
                let kind = format!("player.{which}.weapon.{slot}.type");
                let held = read_field(save, &kind)?;
                let is_empty = held == NO_WEAPON;
                edits.push((kind, if is_empty { weapon.to_string() } else { held }));
                let rounds = format!("player.{which}.weapon.{slot}.ammo");
                edits.push(if is_empty { (rounds, ammo.to_string()) } else { at_least(save, rounds, ammo)? });
            }
            return Ok(());
        })?,
        "stunt-jumps-complete" => stunt_jump_edits(save)?,
        "snapshots-complete" => collection_edits(save, &SNAPSHOTS)?,
        "horseshoes-complete" => collection_edits(save, &HORSESHOES)?,
        "oysters-complete" => collection_edits(save, &OYSTERS)?,
        other =>
        {
            let names: Vec<&str> = PRESETS.iter().map(|preset| preset.name).collect();
            return Err(AppError::Usage(format!(
                "unknown preset `{other}`; known presets: {}",
                names.join(", ")
            )));
        }
    };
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

/// The write that brings a number up to `wanted`. A player who has more keeps it.
fn at_least(save: &SaSaveFile, address: String, wanted: u32) -> Result<(String, String), AppError>
{
    let held = read_field(save, &address)?;
    let has_more = held.parse::<f64>().is_ok_and(|held| return held > f64::from(wanted));
    return Ok((address, if has_more { held } else { wanted.to_string() }));
}

fn player_edits(
    save: &SaSaveFile,
    mut push: impl FnMut(usize, &mut Vec<(String, String)>) -> Result<(), AppError>,
) -> Result<Vec<(String, String)>, AppError>
{
    let players = read_u32(save.payload(2), 0).unwrap_or_default();
    let mut edits = Vec::new();
    for which in 0..players as usize
    {
        push(which, &mut edits)?;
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
    if count > 0
    {
        edits.push((format!("stats.int.{JUMPS_FOUND}"), count.to_string()));
        edits.push((format!("stats.int.{JUMPS_DONE}"), count.to_string()));
    }
    return Ok(edits);
}

fn read_field(save: &SaSaveFile, address: &str) -> Result<String, AppError>
{
    return resolve(save, address)?
        .read(&save.bytes)
        .ok_or_else(|| return AppError::Usage(format!("`{address}` cannot be read from this save")));
}

fn read_number(save: &SaSaveFile, address: &str) -> Result<u32, AppError>
{
    let held = read_field(save, address)?;
    return held.parse().map_err(|_| return AppError::Usage(format!("`{address}` holds `{held}`, which is no number")));
}

fn collection_edits(save: &SaSaveFile, collection: &Collection) -> Result<Vec<(String, String)>, AppError>
{
    let mut edits = Vec::new();
    let mut taken = 0u32;
    for which in 0..PICKUP_CAPACITY
    {
        let model = read_field(save, &format!("pickup.{which}.model"))?;
        let kind = read_field(save, &format!("pickup.{which}.type"))?;
        if model == collection.model.to_string() && kind == collection.kind.to_string()
        {
            edits.push((format!("pickup.{which}.type"), "0".to_string()));
            edits.push((format!("pickup.{which}.flags"), TAKEN_FLAGS.to_string()));
            taken = taken.saturating_add(1);
        }
    }
    if taken > 0
    {
        let address = format!("stats.int.{}", collection.count);
        let before = read_field(save, &address)?.parse::<u32>().unwrap_or_default();
        edits.push((address, before.saturating_add(taken).to_string()));
    }
    return Ok(edits);
}
