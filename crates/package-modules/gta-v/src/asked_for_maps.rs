//! Some map files the game never loads by itself: its scripts ask for them. They hold what is
//! there only for a mission or a race, rooms that hang in the sky for a scene, and all states
//! of a place that changes in the story, such as a farmhouse whole and burnt. Without choosing,
//! all states would stand in each other.

use std::collections::BTreeSet;

use sa_mod_manager_gta_v_codec::{MapFile, model_hash};

/// Those that stand there when nothing has happened yet and no mission is on. The files have
/// only the hashes of their names; the names are those that the published scripts of the game
/// ask for (`REQUEST_IPL`).
const STANDING: [&str; 53] = [
    "airfield",
    "atriumglstatic",
    "bh1_47_joshhse_unburnt",
    "bh1_47_joshhse_unburnt_lod",
    "bnkheist_apt_norm",
    "bnkheist_apt_norm_lod",
    "canyonriver01",
    "canyonriver01_lod",
    "cargoship",
    "carwash_with_spinners",
    "ch1_02_closed",
    "coroner_int_off",
    "coronertrash",
    "cs1_02_cf_offmission",
    "cs3_05_water_grp1",
    "cs3_05_water_grp1_lod",
    "des_smash2_startimap",
    "des_stilthouse_imapstart",
    "dockcrane1",
    "dt1_03_gr_closed",
    "dt1_05_fib2_normal",
    "dt1_05_hc_remove",
    "dt1_05_hc_remove_lod",
    "dt1_17_oldbill",
    "dt1_21_prop_lift",
    "facelobbyfake",
    "farm",
    "farm_lod",
    "farm_props",
    "farmint_cap",
    "ferris_finale_anim",
    "fiblobbyfake",
    "gasstation_ipl_group1",
    "golfflags",
    "hw1_02_oldbill",
    "hw1_emissive_oldbill",
    "id2_14_pre_no_int",
    "jewel2fake",
    "methtrailer_grp1",
    "railing_start",
    "rc12b_default",
    "sc1_01_oldbill",
    "sc1_14_oldbill",
    "scafstartimap",
    "smboat",
    "sp1_10_fake_interior",
    "tankerexp_grp0",
    "trailerparka_grp1",
    "trailerparkb_grp1",
    "trailerparkc_grp1",
    "trailerparkd_grp1",
    "trailerparke_grp1",
    "trevorsmp",
];

/// The map files of what stands there in ordinary play: all that the game loads by itself, of
/// the others those above, and the files with their simple versions.
pub(crate) fn standing<'a>(maps: Vec<&'a MapFile>) -> Vec<&'a MapFile>
{
    let chosen: BTreeSet<u32> = STANDING.iter().map(|name| return model_hash(name)).collect();
    let stands = |map: &MapFile| return !map.is_asked_for || chosen.contains(&map.name);
    let parents: BTreeSet<u32> = maps.iter().filter(|map| return stands(map)).map(|map| return map.parent).collect();
    return maps.into_iter().filter(|map| return stands(map) || parents.contains(&map.name)).collect();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn of_what_scripts_ask_for_only_the_ordinary_state_stands()
    {
        let map = |name: &str, parent: u32, is_asked_for: bool| return MapFile { name: model_hash(name), parent, is_asked_for, things: Vec::new() };
        let files = [
            map("dt1_12", 0, false),
            map("farm", 7, true),
            map("farm_burnt", 8, true),
            MapFile { name: 7, parent: 0, is_asked_for: true, things: Vec::new() },
            MapFile { name: 8, parent: 0, is_asked_for: true, things: Vec::new() },
        ];
        let names: Vec<u32> = standing(files.iter().collect()).iter().map(|map| return map.name).collect();
        assert_eq!(names, [model_hash("dt1_12"), model_hash("farm"), 7]);
    }
}
