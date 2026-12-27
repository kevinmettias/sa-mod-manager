//! Save modification times: recorded per file, restored on materialize, and
//! ties broken by GTA IV in-game recency so the newest save stays newest.

use crate::prelude::FixtureValue;
use super::*;

const BASE_NANOS: u64 = 1_700_000_000_000_000_000;

/// A game folder whose package orders equally dated saves by what was played.
fn gta_iv_install() -> PathBuf
{
    let root = fixture();
    fs::write(root.join("GTAIV.exe"), b"exe").fixture("write the executable");
    return root;
}

fn profile(live: &Path) -> PathBuf
{
    let path = live.join("Profiles").join("C3BFDF1A");
    fs::create_dir_all(&path).fixture("create profile");
    return path;
}

fn write_gt_iv_saves(live: &Path, older_mtime: u64, newer_mtime: u64)
{
    let folder = profile(live);
    let manual = folder.join("SGTA404");
    let autosave = folder.join("SGTA412");
    fs::write(&manual, sample_gta_iv_save_bytes(14_549_870, 1, 8, 6, 5)).fixture("write manual save");
    fs::write(&autosave, sample_gta_iv_save_bytes(15_330_281, 1, 8, 12, 37)).fixture("write autosave");
    set_file_mtime_nanos(&manual, older_mtime).fixture("date manual save");
    set_file_mtime_nanos(&autosave, newer_mtime).fixture("date autosave");
}

fn mtime_of(path: &Path) -> u64
{
    return file_mtime_nanos(path).fixture("file modification time");
}

#[test]
fn a_manifest_records_each_files_modification_time()
{
    let root = gta_iv_install();
    let live = root.join("live");
    let older = BASE_NANOS;
    let newer = BASE_NANOS + 13 * 60 * 1_000_000_000;
    write_gt_iv_saves(&live, older, newer);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let index = read_save_set_index(&root, "main").fixture("index");
    let files = &index.revisions.first().expect("first revision").roots.first().expect("first root").files;
    let find = |name: &str| {
        return files.iter().find(|file| file.path.ends_with(name)).expect("save entry");
    };
    assert_eq!(find("SGTA404").mtime_unix_nanos, Some(older));
    assert_eq!(find("SGTA412").mtime_unix_nanos, Some(newer));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn materializing_restores_the_recorded_times_over_a_cloud_sync_tie()
{
    // The Rockstar Launcher swaps changed saves into place and GTA IV loads the
    // file with the newest modification time. When a sync leaves both saves at
    // the same second, the lower slot (the older manual save) wins the tie.
    let root = gta_iv_install();
    let live = root.join("live");
    let older = BASE_NANOS;
    let newer = BASE_NANOS + 13 * 60 * 1_000_000_000;
    write_gt_iv_saves(&live, older, newer);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let revision = find_revision(&read_save_set_index(&root, "main").fixture("index"), None)
        .fixture("active")
        .id
        .clone();
    // Cloud sync rewrites both saves to the same second.
    let tied = BASE_NANOS + 2 * 3_600 * 1_000_000_000;
    set_file_mtime_nanos(&profile(&live).join("SGTA404"), tied).fixture("tie manual save");
    set_file_mtime_nanos(&profile(&live).join("SGTA412"), tied).fixture("tie autosave");

    materialize_revision(&root, "main", &revision, &roots).fixture("materialize");

    assert_eq!(mtime_of(&profile(&live).join("SGTA404")), older);
    assert_eq!(mtime_of(&profile(&live).join("SGTA412")), newer);
    assert!(
        mtime_of(&profile(&live).join("SGTA412")) > mtime_of(&profile(&live).join("SGTA404")),
        "the autosave with the newer in-game state stays newest"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_tie_already_present_at_capture_is_broken_by_in_game_recency()
{
    let root = gta_iv_install();
    let live = root.join("live");
    let tied = BASE_NANOS + 2 * 3_600 * 1_000_000_000;
    write_gt_iv_saves(&live, tied, tied);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let index = read_save_set_index(&root, "main").fixture("index");
    let files = &index.revisions.first().expect("first revision").roots.first().expect("first root").files;
    let manual = files.iter().find(|file| file.path.ends_with("SGTA404")).expect("manual save");
    let autosave = files.iter().find(|file| file.path.ends_with("SGTA412")).expect("autosave");
    assert!(
        autosave.mtime_unix_nanos.expect("recorded") > tied,
        "the newest in-game save is moved past the tied second"
    );
    assert_eq!(manual.mtime_unix_nanos, Some(tied), "the older save keeps its cloud-synced time");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_legacy_manifest_without_times_orders_tied_live_saves_by_in_game_recency()
{
    // Revisions written before modification times were kept still hold both
    // GTA IV saves. Their live files carry the cloud-sync tie; materializing
    // must still leave the newer in-game save newest.
    let root = gta_iv_install();
    let live = root.join("live");
    let older = BASE_NANOS;
    let newer = BASE_NANOS + 13 * 60 * 1_000_000_000;
    write_gt_iv_saves(&live, older, newer);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let mut index = read_save_set_index(&root, "main").fixture("index");
    for revision in &mut index.revisions
    {
        for root_manifest in &mut revision.roots
        {
            for file in &mut root_manifest.files
            {
                file.mtime_unix_nanos = None;
            }
        }
    }
    write_save_set_index(&root, &index).fixture("write legacy index");
    let tied = BASE_NANOS + 2 * 3_600 * 1_000_000_000;
    set_file_mtime_nanos(&profile(&live).join("SGTA404"), tied).fixture("tie manual save");
    set_file_mtime_nanos(&profile(&live).join("SGTA412"), tied).fixture("tie autosave");

    materialize_revision(&root, "main", &index.active.expect("active"), &roots).fixture("materialize");

    assert!(mtime_of(&profile(&live).join("SGTA412")) > tied);
    assert_eq!(mtime_of(&profile(&live).join("SGTA404")), tied);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_save_that_matches_its_manifest_but_has_a_tied_time_gets_its_old_time_back()
{
    let root = gta_iv_install();
    let live = root.join("live");
    let older = BASE_NANOS;
    let newer = BASE_NANOS + 13 * 60 * 1_000_000_000;
    write_gt_iv_saves(&live, older, newer);
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let revision = find_revision(&read_save_set_index(&root, "main").fixture("index"), None)
        .fixture("active")
        .id
        .clone();
    let manual = profile(&live).join("SGTA404");
    let autosave = profile(&live).join("SGTA412");
    let tied = BASE_NANOS + 2 * 3_600 * 1_000_000_000;
    set_file_mtime_nanos(&manual, tied).fixture("tie manual save");
    set_file_mtime_nanos(&autosave, tied).fixture("tie autosave");
    let before = (fs::read(&manual).fixture("read manual"), fs::read(&autosave).fixture("read autosave"));

    materialize_revision(&root, "main", &revision, &roots).fixture("materialize");

    assert_eq!(fs::read(&manual).fixture("read manual"), before.0, "content untouched");
    assert_eq!(fs::read(&autosave).fixture("read autosave"), before.1, "content untouched");
    assert_eq!(mtime_of(&autosave), newer);
    assert_eq!(mtime_of(&manual), older);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_non_gta_file_that_is_not_a_rockstar_save_keeps_its_recorded_time()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"one");
    let when = BASE_NANOS;
    set_file_mtime_nanos(&live.join("GTASAsf1.b"), when).fixture("date save");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let revision = find_revision(&read_save_set_index(&root, "main").fixture("index"), None)
        .fixture("active")
        .id
        .clone();
    let target = root.join("target");
    let targets = [SaveRootSource {
        label: "saves",
        path: &target,
    }];
    materialize_revision(&root, "main", &revision, &targets).fixture("materialize");
    assert_eq!(mtime_of(&target.join("GTASAsf1.b")), when);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// The slot `newest` picks of a manual save and an autosave the game made after
/// it, dated `manual_unix` and `autosave_unix`.
fn newest_slot(autosave_bytes: &[u8], manual_unix: u64, autosave_unix: u64) -> String
{
    let root = gta_iv_install();
    let live = root.join("live");
    write_gt_iv_saves(&live, BASE_NANOS, BASE_NANOS);
    let folder = profile(&live);
    fs::write(folder.join("SGTA412"), autosave_bytes).fixture("write autosave");
    let saves = [("SGTA404", manual_unix), ("SGTA412", autosave_unix)].map(|(slot, written_unix)| {
        return DatedSave { path: slot.to_string(), written_unix, content: folder.join(slot) };
    });
    let newest = SaveRecency::for_game(&root).newest(&saves).expect("a newest save").path.clone();
    fs::remove_dir_all(&root).fixture("remove fixture");
    return newest;
}

#[test]
fn saves_a_cloud_client_wrote_a_moment_apart_go_by_what_was_played()
{
    let autosave = sample_gta_iv_save_bytes(15_330_281, 1, 8, 12, 37);
    assert_eq!(newest_slot(&autosave, 1_001, 1_000), "SGTA412", "one sync wrote the older save last");
    assert_eq!(newest_slot(&autosave, 1_000, 1_001), "SGTA412");
}

#[test]
fn a_save_from_a_minute_later_is_the_newest_whatever_was_played()
{
    let autosave = sample_gta_iv_save_bytes(15_330_281, 1, 8, 12, 37);
    assert_eq!(newest_slot(&autosave, 1_060, 1_000), "SGTA404", "the player went back to an older save");
}

#[test]
fn the_date_decides_when_a_save_does_not_say_when_it_was_played()
{
    assert_eq!(newest_slot(b"not a save", 1_001, 1_000), "SGTA404");
    assert_eq!(newest_slot(b"not a save", 1_000, 1_001), "SGTA412");
}

/// The plain header of a GTA V save with the title the load menu shows.
fn gta_v_header(title: &str) -> Vec<u8>
{
    use sa_mod_manager_gta_v_codec::{HEADER_SIZE, TITLE_END, title_checksum};
    let mut header = 1_u32.to_be_bytes().to_vec();
    header.extend(title.encode_utf16().flat_map(u16::to_le_bytes));
    header.resize(HEADER_SIZE, 0);
    let checksum = title_checksum(&header).fixture("checksum");
    header.truncate(TITLE_END);
    header.extend(checksum.to_be_bytes());
    return header;
}

#[test]
fn gta_v_saves_of_one_sync_go_by_the_date_in_their_titles()
{
    let root = fixture();
    fs::write(root.join("GTA5_Enhanced.exe"), b"exe").fixture("write the executable");
    let titles = [("SGTA50000", "A Job (50.8%) - 12/24/26 00:38:23", 1_000), ("SGTA50015", "(Autosave) A Job (50.8%) - 12/24/26 00:31:17", 1_001)];
    let saves = titles.map(|(slot, title, written_unix)| {
        fs::write(root.join(slot), gta_v_header(title)).fixture("write a save");
        return DatedSave { path: slot.to_string(), written_unix, content: root.join(slot) };
    });
    let newest = SaveRecency::for_game(&root).newest(&saves).expect("a newest save");
    assert_eq!(newest.path, "SGTA50000", "the sync wrote the older autosave last");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
