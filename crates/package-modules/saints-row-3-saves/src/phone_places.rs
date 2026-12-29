//! Where the wanted vehicles and the targets are that the phone of the game lists.
//!
//! The tables of the game name a point of the city, a shop or a hood for each
//! (`sr3_city_chop_shop.xtbl` and `sr3_city_hitman.xtbl`). What drives around in a hood
//! or is drawn out anywhere in it is put in the middle of the hood.

use crate::city::{city, files};
use sa_mod_manager_volition_codecs::saints_row_3::Spot;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use serde_json::{Value, json};

pub(crate) const PHONE_CODEC: &str = "saints-row-3-saves.phone-places";

/// The items of `vehicle-thefts` and what the game calls their places. The Lockdown
/// and the N-Forcer come after the player wherever that is.
const VEHICLES: [(&str, &str); 28] = [
    ("sovereign", "HOOD_DT_03"),
    ("emu", "HOOD_NW_04"),
    ("status-quo", "chop01_target3_spawn"),
    ("mixmaster", "HOOD_YEARWOOD"),
    ("justice", "HOOD_DT_01"),
    ("titan", "HOOD_POINT_PRYOR"),
    ("halberd", "HOOD_NW_04"),
    ("neuron", "HOOD_DT_01"),
    ("torch", "chop02_target3_spawn"),
    ("vortex", "HOOD_DT_02"),
    ("kaneda", "HOOD_BRIDGEPORT"),
    ("temptress", "HOOD_NEW_BARANEC"),
    ("bootlegger", "HOOD_NE_03"),
    ("compensator", "chop03_target2_spawn"),
    ("sandstorm", "HOOD_NW_01"),
    ("scrubber", "HOOD_DT_03"),
    ("trash-truck", "HOOD_NE_02"),
    ("peterliner", "chop03_target5_spawn"),
    ("shark", "chop04_target1_spawn"),
    ("miami", "chop04_target2_spawn"),
    ("oppressor", "chop04_target3_spawn"),
    ("commander", "chop04_target4_spawn"),
    ("stork", "chop04_target5_spawn"),
    ("woodpecker", "chop04_target6_spawn"),
    ("tornado", "chop05_target3_spawn"),
    ("vulture", "chop05_target4_spawn"),
    ("challenger", "chop05_target5_spawn"),
    ("condor", "chop05_target6_spawn"),
];

/// The items of `assassinations`. Lt. Gorshin and Blaize come in a whole district.
const TARGETS: [(&str, &str); 34] = [
    ("1-dj-enigmus", "HOOD_NW_03"),
    ("1-karl", "HOOD_NE_01"),
    ("1-almonzo", "HOOD_DOWNERS_GROVE"),
    ("1-smoov", "HOOD_DT_01"),
    ("1-michael", "HOOD_NW_02"),
    ("1-alejandro", "_d_hitman_target_ahv1"),
    ("2-luther", "HOOD_DT_02"),
    ("2-mike", "HOOD_NE_03"),
    ("2-chandler", "HOOD_DT_03"),
    ("2-officer-dealy", "HOOD_BRIDGEPORT"),
    ("2-clovis", "HOOD_NE_02"),
    ("2-kirsten", "nw_planetsaints"),
    ("2-gerrard", "_d_hitman_target_ahv2"),
    ("3-tony", "ne_leather"),
    ("3-jake", "HOOD_NW_03"),
    ("3-agnes", "_d_hitman_target_1c"),
    ("3-harry", "_d_hitman_target_3d"),
    ("3-andre", "HOOD_NE_04"),
    ("3-lucas", "HOOD_NW_01"),
    ("3-whitney", "_d_hitman_target_ahv3"),
    ("4-brutus", "_d_hitman_target_4a"),
    ("4-pr0tip", "_d_hitman_target_4c"),
    ("4-dr-wang", "image2"),
    ("5-bernie", "_d_hitman_target_5a"),
    ("5-randall", "HOOD_POINT_PRYOR"),
    ("5-mr-dickson", "_d_hitman_target_5c"),
    ("5-jim", "_d_hitman_target_5d"),
    ("6-mr-hess", "_d_hitman_target_6a"),
    ("6-grigor", "_d_hitman_target_6b"),
    ("6-oliver", "HOOD_NW_04"),
    ("6-danny", "HOOD_YEARWOOD"),
    ("7-barry", "_d_survival_target_7a"),
    ("7-sgt-steiner", "_d_hitman_target_7b"),
    ("7-ulysses", "_d_hitman_target_7c"),
];

/// The places by the ids of the checklist. One that this version of the city does
/// not have is left out.
pub(crate) fn marker_positions() -> Value
{
    let city = city(files());
    let places = VEHICLES.iter().chain(&TARGETS).filter_map(|(item, name)| return Some((*item, city.place_called(name)?)));
    let (ids, spots): (Vec<&str>, Vec<Spot>) = places.unzip();
    if ids.is_empty()
    {
        refuse("the zones of the city hold none of the places that the phone lists");
    }
    let positions: Vec<[f64; 2]> = spots.iter().map(|spot| return spot.position).collect();
    let heights: Vec<Option<f64>> = spots.iter().map(|spot| return spot.height).collect();
    return json!({ "positions": positions, "ids": ids, "heights": heights });
}
