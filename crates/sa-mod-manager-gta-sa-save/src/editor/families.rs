//! Named fields for the remaining small blocks: game logic (4), paths (5),
//! restart locations (8), gangs (11), set pieces (17), ped relationships (19),
//! IPL flags (21), shopping (22), ENEX (25), radio (26) and 3D markers (27).

use crate::prelude::*;

use super::address::ResolvedField;
use super::schema::payload_u32;

mod game_logic;
mod path;
mod restart;
mod gang;
mod set_piece;
mod ped_relationship;
mod ipl;
mod shopping;
mod enex;
mod radio;
mod marker;

use self::game_logic::LOGIC_BLOCK;
use self::game_logic::LOGIC_HEADER;
use self::game_logic::AFTER_DEATH_BYTES;
use self::game_logic::LOGIC_FIELDS;
use self::game_logic::AFTER_DEATH_FIELDS;
use self::game_logic::resolve_game_logic;
use self::path::PATH_BLOCK;
use self::path::PATH_HEADER;
use self::path::PATH_BYTES;
use self::path::PATH_FIELDS;
use self::path::resolve_path;
use self::restart::RESTART_ENTRY_FIELDS;
use self::restart::RESTART_OVERRIDE_FIELDS;
use self::restart::restart_counts;
use self::restart::resolve_restart;
use self::gang::GANG_CAPACITY;
use self::gang::GANG_FIELDS;
use self::gang::resolve_gang;
use self::set_piece::SET_PIECE_CAPACITY;
use self::set_piece::SET_PIECE_FIELDS;
use self::set_piece::resolve_set_piece;
use self::ped_relationship::PED_REL_CAPACITY;
use self::ped_relationship::PED_REL_FIELDS;
use self::ped_relationship::resolve_ped_relationship;
use self::ipl::IPL_FLAGS;
use self::ipl::resolve_ipl;
pub(crate) use self::shopping::{SHOPPING_BLOCK, size_offset as shopping_size_offset};
use self::shopping::PRICE_FIELDS;
use self::shopping::resolve_shopping;
use self::shopping::shopping_counts;
use self::enex::ENEX_BLOCK;
use self::enex::ENEX_RECORD_FIELDS;
use self::enex::enex_record_limit;
use self::enex::resolve_enex;
use self::radio::RADIO_FLAGS;
use self::radio::RADIO_TAIL_FIELDS;
use self::radio::resolve_radio;
use self::marker::MARKER_CAPACITY;
use self::marker::MARKER_FIELDS;
use self::marker::resolve_marker;

/// Resolve one of the small-block address families.
pub fn resolve(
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

/// Every named address these families contribute to the dump/diff/UI listing.
pub fn enumerate(save: &SaSaveFile, out: &mut Vec<String>)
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
    let (prices, flags) = shopping_counts(save);
    for index in 0..prices
    {
        for (name, _, _) in PRICE_FIELDS
        {
            out.push(format!("shopping.price.{index}.{name}"));
        }
    }
    for which in 0..flags
    {
        out.push(format!("shopping.flag.{which}"));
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
