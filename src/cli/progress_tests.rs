use crate::capabilities::parse_save_layout;
use crate::capabilities::progress::{
    CategoryProgress, ManualMarks, ProgressReport, SaveToCheck, evaluate_progress, load_checklist,
    parse_progress,
};
use crate::capabilities::world_map::load_world_map_model;
use crate::capabilities::world_map::model::WorldMapLoadRequest;
use crate::prelude::*;
use crate::workspace::save_editing::beside::read_beside_file;

fn repo_path(parts: &[&str]) -> PathBuf
{
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for part in parts
    {
        path = path.join(part);
    }
    return path;
}

fn gta_progress_report() -> ProgressReport
{
    return gta_progress_report_with(&[]);
}

/// The checklist of the San Andreas fixture with some fields set otherwise.
fn gta_progress_report_with(set: &[(&str, serde_json::Value)]) -> ProgressReport
{
    let bytes = fs::read(repo_path(&[
        "packages",
        "gta-sa",
        "fixtures",
        "progress_fixture.b",
    ]))
    .expect("read the fixture save");
    return package_report_with("gta-sa", "progress_fixture.b", &bytes, set);
}

/// The checklist of one package's data for a save given as bytes.
fn package_report(package: &str, file_name: &str, bytes: &[u8]) -> ProgressReport
{
    return package_report_with(package, file_name, bytes, &[]);
}

fn package_report_with(package: &str, file_name: &str, bytes: &[u8], set: &[(&str, serde_json::Value)]) -> ProgressReport
{
    let layout_text = fs::read_to_string(repo_path(&["packages", package, "save-layout.toml"]))
        .expect("read the save layout");
    let progress_text = fs::read_to_string(repo_path(&["packages", package, "progress.toml"]))
        .expect("read the progress layout");
    let layout = parse_save_layout(&layout_text).expect("parse the save layout");
    let progress = parse_progress(&progress_text).expect("parse the progress layout");
    let size = u64::try_from(bytes.len()).expect("fixture size fits u64");
    let save_format = layout
        .match_file(file_name, size)
        .expect("the layout matches the save");
    let mut annotated = save_format.interpret(bytes).expect("interpret the save");
    for (path, value) in set
    {
        let field = annotated.fields.iter_mut().find(|field| return field.path == *path).expect("a field of the save");
        field.value = value.clone();
    }
    assert!(
        annotated
            .checksum
            .as_ref()
            .is_some_and(|checksum| checksum.verified),
        "the save's checksum verifies"
    );
    return evaluate_progress(&progress, &annotated, &ManualMarks::default());
}

fn category<'a>(report: &'a ProgressReport, id: &str) -> &'a CategoryProgress
{
    return report
        .categories
        .iter()
        .find(|category| return category.id == id)
        .expect("category exists");
}

/// The ids of the items a category reports as done.
fn done_items(category: &CategoryProgress) -> usize
{
    return category
        .item_states
        .iter()
        .filter(|state| return **state == Some(true))
        .count();
}

const AWARD_CATEGORIES: [&str; 16] = [
    "missions_los_santos",
    "missions_badlands",
    "missions_san_fierro",
    "missions_desert",
    "missions_las_venturas",
    "missions_return",
    "races",
    "schools",
    "vehicle_jobs",
    "assets",
    "challenges",
    "gyms",
    "shooting_range",
    "export_lists",
    "properties",
    "collection_awards",
];

#[test]
fn gta_progress_fixture_reports_literal_collectibles()
{
    let report = gta_progress_report();
    let tags = category(&report, "tags");
    assert_eq!((tags.done, tags.missing, tags.unknown, tags.total), (3, 97, 0, 100));
    assert_eq!(
        tags.item_states.get(..5),
        Some([Some(true), Some(true), Some(true), Some(false), Some(false)].as_slice()),
        "255, 240 and 229 are sprayed; 228 and 128 are not"
    );
    let snapshots = category(&report, "snapshots");
    assert_eq!((snapshots.done, snapshots.missing, snapshots.unknown), (12, 38, 0));
    assert_eq!(snapshots.count, Some(12));
    assert_eq!(snapshots.item_states.get(37).copied().flatten(), Some(false));
    assert_eq!(snapshots.item_states.get(38).copied().flatten(), Some(true));
    let horseshoes = category(&report, "horseshoes");
    assert_eq!((horseshoes.done, horseshoes.missing, horseshoes.unknown), (7, 43, 0));
    assert_eq!(
        horseshoes.item_states.first().copied().flatten(),
        Some(true),
        "a slot the game used for another pickup still means collected"
    );
    let oysters = category(&report, "oysters");
    assert_eq!((oysters.done, oysters.missing, oysters.unknown), (0, 50, 0));
    let jumps = category(&report, "unique_stunt_jumps");
    assert_eq!((jumps.done, jumps.missing, jumps.unknown), (2, 68, 0));
}

#[test]
fn districts_count_only_while_gang_wars_are_open()
{
    let of = |is_open: bool| {
        let report = gta_progress_report_with(&[("gang_wars.enabled", serde_json::json!(is_open))]);
        let territories = category(&report, "territories");
        return (territories.done, territories.missing, territories.total, territories.not_counted.clone());
    };
    assert_eq!(of(true), (2, 51, 53, None));
    let (done, missing, total, note) = of(false);
    assert_eq!((done, missing, total), (0, 53, 53), "nobody won what Grove Street has in a new game");
    assert!(note.is_some_and(|note| return note.starts_with("the save holds 2 that") && note.contains("Doberman")));
}

#[test]
fn gta_progress_fixture_awards_add_up_to_the_games_points()
{
    let report = gta_progress_report();
    assert_eq!(
        report.game_percent,
        Some(serde_json::json!(11.76)),
        "22 of the game's 187 points"
    );
    let mut total = 0usize;
    let mut done = 0usize;
    for id in AWARD_CATEGORIES
    {
        let awards = category(&report, id);
        assert_eq!(awards.unknown, 0, "{id} is confirmed by the game's own figure");
        total = total.saturating_add(awards.total);
        done = done.saturating_add(done_items(awards));
    }
    assert_eq!(total, 187, "one item per point of the game's own 100%");
    assert_eq!(done, 22);
    let missing = |category_id: &str, item: &str| {
        return category(&report, category_id)
            .missing_items
            .iter()
            .any(|missing| return missing.id == item);
    };
    assert!(!missing("missions_los_santos", "management-issues"));
    assert!(missing("missions_los_santos", "house-party"), "half-played missions are missing");
    assert!(missing("missions_san_fierro", "jizzy"));
    assert!(!missing("vehicle_jobs", "paramedic"), "a flag of 2 is still done");
    assert!(!missing("export_lists", "list-1"));
    assert!(missing("export_lists", "list-2"));
    assert!(!missing("properties", "zeros-rc-shop"));
    assert!(missing("properties", "wang-cars-showroom"));
}

/// The diversion levels of a synthetic `profile.dat`: every statistic is a
/// length byte and its value, at the places the package layout reads.
const PROFILE_LEVELS: [(usize, u32); 8] = [
    (0x268, 10),
    (0x277, 3),
    (0x281, 0),
    (0x295, 1),
    (0x2A4, 0),
    (0x2E7, 8),
    (0x2F6, 0),
    (0x300, 2),
];

fn synthetic_profile() -> Vec<u8>
{
    let mut bytes = vec![0u8; 0x7AE];
    for (offset, levels) in PROFILE_LEVELS
    {
        write_test_range(&mut bytes, offset.saturating_sub(1), &[4]);
        write_test_range(&mut bytes, offset, &levels.to_le_bytes());
    }
    return bytes;
}

fn write_test_range(bytes: &mut [u8], offset: usize, data: &[u8])
{
    let end = offset.checked_add(data.len()).expect("range end fits");
    bytes
        .get_mut(offset..end)
        .expect("test buffer range")
        .copy_from_slice(data);
}

fn figures(category: &CategoryProgress) -> (usize, usize, usize, usize)
{
    return (category.done, category.missing, category.unknown, category.total);
}

#[test]
fn sr2_progress_fixture_reports_every_category_with_the_profile_beside_the_save()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-sr2-checklist-{}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("create the save folder");
    let save = root.join("progress_fixture.bbsave");
    let bytes = fs::read(repo_path(&[
        "packages",
        "saints-row-2",
        "fixtures",
        "progress_fixture.bbsave",
    ]))
    .expect("read the fixture save");
    fs::write(&save, &bytes).expect("write the save");
    let report = || {
        let to_check = SaveToCheck {
            path: &save,
            bytes: &bytes,
            beside: &|name| return read_beside_file(&save, name),
        };
        return load_checklist(&to_check, &root)
            .expect("load the checklist")
            .expect("a package knows the save")
            .report(&ManualMarks::default());
    };

    let alone = report();
    assert_eq!(alone.game_percent, Some(serde_json::json!(11)));
    for (id, expected) in [
        ("cds", (3, 47, 0, 50)),
        ("stunt_jumps", (2, 78, 0, 80)),
        ("secret_areas", (1, 24, 7, 32)),
        ("barnstorming", (1, 34, 0, 35)),
        ("missions", (7, 35, 0, 42)),
        ("strongholds", (2, 12, 0, 14)),
        ("activities", (8, 130, 0, 138)),
        ("tags", (4, 46, 0, 50)),
        ("hitman", (8, 22, 0, 30)),
        ("chop_shops", (10, 30, 0, 40)),
        ("races", (2, 25, 0, 27)),
        ("cribs", (2, 9, 0, 11)),
        ("territories", (6, 39, 0, 45)),
        ("explored_hoods", (52, 0, 0, 52)),
        ("diversion_levels", (0, 0, 76, 76)),
        ("race_golds", (1, 26, 0, 27)),
        ("optional_activities", (0, 2, 0, 2)),
        ("levels", (0, 2, 0, 2)),
        ("stores", (0, 90, 0, 90)),
        // Both are in the profile, which is not beside this save yet.
        ("tricks", (0, 0, 26, 26)),
        ("trophies", (0, 0, 7, 7)),
        // The fixture has nothing but zeros where these stand, and no record of a homie.
        ("rewards", (0, 120, 0, 120)),
        ("crib_upgrades", (0, 34, 0, 34)),
        ("crib_weapons", (0, 40, 0, 40)),
        ("homies", (0, 0, 9, 9)),
        ("coop_missions", (0, 42, 0, 42)),
        ("coop_activities", (0, 23, 0, 23)),
        ("clothes", (0, 449, 0, 449)),
        ("tattoos", (0, 269, 0, 269)),
        ("fuzz_crimes", (0, 32, 0, 32)),
        ("phone_numbers", (0, 34, 0, 34)),
    ]
    {
        assert_eq!(figures(category(&alone, id)), expected, "{id}");
    }
    assert_eq!(alone.categories.len(), 31);
    let left_out: Vec<&str> = alone
        .categories
        .iter()
        .flat_map(|category| return &category.left_out_items)
        .map(|item| return item.id.as_str())
        .collect();
    assert_eq!(
        left_out,
        [
            "dlc04", "dlc05", "atv_mall", "SB_Aisha", "Ultor_Yacht", "Ultor_Phillips", "gold-atv_mall", "aisha",
            "carlos", "luz",
        ],
        "a stock save has no record of what a mod adds"
    );
    assert_eq!(
        category(&alone, "secret_areas").unknown_reason.as_deref(),
        Some("the save counts 2 done, but names only 1 of them"),
        "the save cuts off the records of seven secret areas"
    );
    assert_eq!(
        category(&alone, "diversion_levels").unknown_reason.as_deref(),
        Some("not known here, as there is no `profile.dat` beside this save")
    );

    fs::write(root.join("profile.dat"), synthetic_profile()).expect("write the profile");
    let with_profile = report();
    let levels = category(&with_profile, "diversion_levels");
    assert_eq!(figures(levels), (24, 52, 0, 76));
    let missing = |id: &str| return levels.missing_items.iter().any(|item| return item.id == id);
    assert!(!missing("ambulance-10"));
    assert!(!missing("fire-truck-3"));
    assert!(missing("fire-truck-4"));
    assert!(!missing("flashing-8"));
    assert!(missing("ho-ing-3"));
    assert_eq!(figures(category(&with_profile, "cds")), (3, 47, 0, 50));
    let map = load_world_map_model(&WorldMapLoadRequest {
        save: SaveToCheck { path: &save, bytes: &bytes, beside: &|name| return read_beside_file(&save, name) },
        game_root: &root,
        other_installs: &|_| return Vec::new(),
        install_root: &root,
        marks: &ManualMarks::default(),
        held_picture: None,
        counts: None,
    });
    let map = map.expect("load the map").expect("a package knows the save");
    assert_eq!(figures(category(&map.progress, "diversion_levels")), (24, 52, 0, 76), "the map reads the profile too");

    let profile = root.join("profile.dat");
    let companion = SaveToCheck {
        path: &profile,
        bytes: &synthetic_profile(),
        beside: &|name| return read_beside_file(&profile, name),
    };
    let refused = load_checklist(&companion, &root).expect_err("the profile is no save");
    assert!(refused.to_string().contains("choose one of the saves"), "{refused}");
    fs::remove_dir_all(&root).expect("remove the save folder");
}

/// The blocks of a GTA IV save, and the data each needs for the layout.
const IV_BLOCKS: usize = 32;
const IV_BLOCK_BYTES: u32 = 0xE000;
const IV_PICKUP_BLOCK: usize = 7;
const IV_STATS_BLOCK: usize = 13;
const IV_PICKUPS: usize = 650;
const IV_PICKUP_BYTES: usize = 84;
/// Where the pigeon count lies, back from the end of the stats block.
const IV_PIGEON_STAT: usize = 4401;

/// A save in the game's framing (a marker and a size before every block) with
/// the given live pickups, as index and object, and the stat of killed pigeons.
fn synthetic_iv_save(pickups: &[(i32, i16)], pigeons_killed: u32) -> Vec<u8>
{
    let size = usize::try_from(IV_BLOCK_BYTES).expect("block size fits");
    return framed_iv_save(0, |block| {
        let mut data = vec![0u8; size];
        if block == IV_PICKUP_BLOCK
        {
            let (_, records) = data.split_at_mut(8);
            for (slot, record) in records.chunks_exact_mut(IV_PICKUP_BYTES).take(IV_PICKUPS).enumerate()
            {
                let (index, object) = pickups.get(slot).copied().unwrap_or((-1, 0));
                write_test_range(record, 0, &index.to_le_bytes());
                write_test_range(record, 0x44, &object.to_le_bytes());
            }
        }
        if block == IV_STATS_BLOCK
        {
            let stat = size.checked_sub(IV_PIGEON_STAT).expect("the stat lies in its block");
            write_test_range(&mut data, stat, &pigeons_killed.to_le_bytes());
        }
        return data;
    });
}

/// The header with the size of the script globals, the blocks and the checksum.
/// Every block starts with its own size.
fn framed_iv_save(globals_size: u32, block_data: impl Fn(usize) -> Vec<u8>) -> Vec<u8>
{
    let mut bytes = vec![0u8; 0x200];
    write_test_range(&mut bytes, 8, &globals_size.to_le_bytes());
    let mut last_block = 0usize;
    for block in 0..IV_BLOCKS
    {
        let mut data = block_data(block);
        let size = u32::try_from(data.len()).expect("block size fits");
        write_test_range(&mut data, 0, &size.to_le_bytes());
        bytes.extend_from_slice(b"BLOCK");
        last_block = bytes.len();
        bytes.extend_from_slice(&data);
    }
    let store = last_block.checked_add(4).expect("the checksum offset fits");
    let sum = bytes.iter().take(store).fold(0u32, |sum, byte| return sum.wrapping_add(u32::from(*byte)));
    write_test_range(&mut bytes, store, &sum.to_le_bytes());
    return bytes;
}

#[test]
fn iv_progress_counts_a_pigeon_as_done_once_its_pickup_is_gone()
{
    const PIGEON: i16 = 2268;
    let alive: Vec<(i32, i16)> = (0..200i32)
        .filter(|pigeon| return *pigeon != 9)
        .map(|pigeon| return (177 + pigeon, if pigeon == 20 { 500 } else { PIGEON }))
        .collect();
    let report = package_report("gta-iv", "SGTA407", &synthetic_iv_save(&alive, 2));
    let pigeons = category(&report, "pigeons");
    assert_eq!(figures(pigeons), (2, 198, 0, 200));
    let done: Vec<usize> = pigeons
        .item_states
        .iter()
        .enumerate()
        .filter(|(_, state)| return **state == Some(true))
        .map(|(index, _)| return index)
        .collect();
    assert_eq!(done, [9, 20], "one pickup is gone, one index went to another object");

    let without_pigeons = package_report("gta-iv", "SGTA407", &synthetic_iv_save(&[], 0));
    let pigeons = category(&without_pigeons, "pigeons");
    assert_eq!((pigeons.missing, pigeons.unknown), (0, 200), "an episode save has no pigeons to miss");
}

/// A base game save whose script globals hold `words` and whose statistics say
/// that one Exotic Export is delivered.
fn iv_save_with_globals(words: &[(usize, u32)]) -> Vec<u8>
{
    const BASE_GAME: u32 = 65055;
    const SCRIPT_BLOCK: usize = 3;
    const EXPORTS_STAT: usize = 3969;
    return framed_iv_save(BASE_GAME, |block| {
        let mut data = vec![0u8; if block == SCRIPT_BLOCK { 0x5_0000 } else { 0xE000 }];
        if block == SCRIPT_BLOCK
        {
            for (offset, word) in words
            {
                write_test_range(&mut data, *offset, &word.to_le_bytes());
            }
        }
        if block == IV_STATS_BLOCK
        {
            let stat = data.len().checked_sub(EXPORTS_STAT).expect("the stat lies in its block");
            write_test_range(&mut data, stat, &1u32.to_le_bytes());
        }
        return data;
    });
}

#[test]
fn iv_progress_names_missions_exports_and_assassinations()
{
    // Offsets inside the script block: see docs/formats/gta-iv-save.md. A mission
    // is 112 bytes: number at 8, flags at 108.
    const PASSED: u32 = 12;
    let first_mission = [(127_120, 1), (127_220, PASSED)];
    let not_chosen = [(127_232, 91), (127_332, 4)];
    let chosen = [(127_344, 92), (127_444, PASSED)];
    let missions_done = (151_568, 2);
    let first_export_delivered = (278_272, 2);
    let first_job_done = (92_484, 1);
    let first_target = (92_552, 7);
    let second_target = (92_556, 3);
    let mut words = Vec::new();
    words.extend(first_mission);
    words.extend(not_chosen);
    words.extend(chosen);
    words.extend([missions_done, first_export_delivered, first_job_done, first_target, second_target]);
    // The random characters: 14 records of 36 bytes, whose word at 32 stays 1
    // until the character was met.
    words.extend((156_304..).step_by(36).take(14).map(|unmet| return (unmet, 1)));
    let report = package_report("gta-iv", "SGTA407", &iv_save_with_globals(&words));

    let story = category(&report, "story_missions");
    let missing = |id: &str| return story.missing_items.iter().any(|item| return item.id == id);
    assert_eq!(figures(story), (2, 84, 0, 86), "the count settles the missions without a record");
    assert!(!missing("mission-91"), "either end of the story finishes it");
    let exports = category(&report, "exotic_exports");
    assert_eq!(figures(exports), (1, 9, 0, 10));
    assert!(
        exports.item_states.iter().all(Option::is_none),
        "the order of the cars is drawn and not saved, so only the count is known"
    );
    let assassinations = category(&report, "assassinations");
    assert_eq!(figures(assassinations), (1, 8, 0, 9));
    assert_eq!(
        assassinations.item_states.get(7).copied().flatten(),
        Some(true),
        "the job at the first place is that of target 7"
    );
    assert_eq!(figures(category(&report, "random_characters_met")), (0, 14, 0, 14));

    let nothing_started = package_report("gta-iv", "SGTA407", &iv_save_with_globals(&[]));
    assert_eq!(figures(category(&nothing_started, "assassinations")), (0, 9, 0, 9));
}
