//! Tests of cleaning up a run: restored originals, created folders, and stacked runs.

use crate::prelude::FixtureValue;
use super::super::{materialize_profile_for_run, prepare_run, PrepareRunOptions};
use crate::prelude::*;
use super::*;

#[test]
fn cleanup_keeps_a_folder_that_existed_before_the_run()
{
    // Rollback removed every empty parent of a removed file up to the game
    // root, so a folder that was there (empty) before the run was deleted.
    let game_root = test_root("run_keeps_prior_dir");
    single_payload_mod(&game_root, &[("sub/a.txt", b"a")]);
    let prior = game_root.join("modloader").join("m").join("sub");
    fs::create_dir_all(&prior).fixture("create the folder the game already had");

    let journal = materialize_profile_for_run(&game_root, "default").fixture("run");
    assert!(prior.join("a.txt").is_file());
    crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");

    assert!(!prior.join("a.txt").exists(), "the run's file is removed");
    assert!(prior.is_dir(), "a folder that existed before the run is kept");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn cleanup_removes_a_folder_the_run_created_even_for_a_blocked_file()
{
    // The copy creates every destination folder up front; a file then
    // blocked (save data is never deployed) left its new folder behind,
    // because rollback only removed folders above files it removed.
    let game_root = test_root("run_removes_created_dir");
    single_payload_mod(&game_root, &[("a.txt", b"a"), ("newdir/GTASAsf1.b", b"save")]);

    let journal = materialize_profile_for_run(&game_root, "default").fixture("run");
    assert!(!game_root.join("modloader").join("m").join("newdir").join("GTASAsf1.b").exists());
    crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");

    assert!(
        !game_root.join("modloader").join("m").join("newdir").exists(),
        "a folder the run created is removed"
    );
    assert!(!game_root.join("modloader").exists(), "so is every folder above it the run created");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn a_run_repeated_within_one_second_still_restores_the_original()
{
    // prepare -> cleanup -> prepare can happen within one second from a
    // script or a host. The second run must journal its own backup of
    // the original rather than inherit the first run's transaction.
    let game_root = test_root("run_same_second");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("a.txt"), b"modded").fixture("write fixture");
    let destination = game_root.join("modloader").join("m");
    fs::create_dir_all(&destination).fixture("create fixture");
    fs::write(destination.join("a.txt"), b"original").fixture("write fixture");
    let config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("m")
        .join("mod.json");
    write_test_mod_config(
        &config,
        "m",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/m",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );

    let first = materialize_profile_for_run(&game_root, "default").fixture("first run");
    crate::planning::rollback_journal(&first, &game_root).fixture("clean up the first run");
    let second = materialize_profile_for_run(&game_root, "default").fixture("second run");
    assert_ne!(first, second, "each run has its own journal");
    assert_eq!(fs::read(destination.join("a.txt")).fixture("read"), b"modded");
    crate::planning::rollback_journal(&second, &game_root).fixture("clean up the second run");
    assert_eq!(
        fs::read(destination.join("a.txt")).fixture("read restored"),
        b"original",
        "cleanup of the second run restores the original"
    );
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn cleaning_up_a_run_again_leaves_a_later_run_alone()
{
    // `cleanup-run` takes a journal path, and every prepare prints a new
    // one, so re-running an earlier cleanup (shell history) names a run
    // that is already rolled back. Its records still matched the files a
    // later run of the same mod deployed, so it rolled that run back and
    // restored its own stale originals over a file the game had updated
    // in between. A journal rolls back once.
    let game_root = test_root("run_cleanup_again");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("shared.txt"), b"modded").fixture("write fixture");
    fs::write(source.join("payload").join("added.txt"), b"added").fixture("write fixture");
    fs::write(game_root.join("shared.txt"), b"original").fixture("write fixture");
    ensure_state(&game_root).fixture("create state");
    let config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("m")
        .join("mod.json");
    write_test_mod_config(
        &config,
        "m",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: ".",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );
    let first = materialize_profile_for_run(&game_root, "default").fixture("first run");
    crate::planning::rollback_journal(&first, &game_root).fixture("clean up the first run");
    // A game update changes the original between the two runs.
    fs::write(game_root.join("shared.txt"), b"updated").fixture("update the original");
    let second = materialize_profile_for_run(&game_root, "default").fixture("second run");

    crate::planning::rollback_journal(&first, &game_root)
        .fixture("cleaning up a finished run again is not an error");

    assert_eq!(
        fs::read(game_root.join("shared.txt")).fixture("read shared"),
        b"modded",
        "the later run's file stays deployed"
    );
    assert!(game_root.join("added.txt").exists(), "and so does the file it added");
    crate::planning::rollback_journal(&second, &game_root).fixture("clean up the second run");
    assert_eq!(
        fs::read(game_root.join("shared.txt")).fixture("read shared"),
        b"updated",
        "the original the game updated comes back, not the older one"
    );
    assert!(!game_root.join("added.txt").exists());
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[cfg(windows)]
#[test]
fn cleaning_up_the_earlier_of_two_stacked_runs_names_the_run_to_clean_first()
{
    // A run prepared over another replaces the earlier run's files, and
    // the earlier run's cleanup then refuses with a bare "changed after
    // this transaction", which does not say that cleaning up the later
    // run first is all it takes.
    let game_root = test_root("stacked_cleanup_order");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("m.txt"), b"one").fixture("version one");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
    ensure_state(&game_root).fixture("create state");
    let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
    write_test_mod_config(
        &config,
        "m",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/m",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );
    let earlier = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the earlier run");
    fs::write(source.join("payload").join("m.txt"), b"two").fixture("version two");
    let later = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the later run");

    let refused = rollback_journal(Path::new(&earlier.journal), &game_root)
        .expect_err("the earlier run's file was replaced")
        .to_string();

    let later_txid = Path::new(&later.journal)
        .file_stem()
        .and_then(OsStr::to_str)
        .fixture("the later run's id")
        .to_string();
    assert!(refused.contains(&later_txid), "the message names the run to clean up first: {refused}");
    rollback_journal(Path::new(&later.journal), &game_root).fixture("clean up the later run");
    rollback_journal(Path::new(&earlier.journal), &game_root).fixture("then the earlier one");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn the_earlier_of_two_stacked_runs_waits_even_when_the_later_one_wrote_nothing()
{
    // A run prepared over another skips every file the earlier one already
    // deployed identically, so its journal holds no record of them, and
    // the earlier run's cleanup found nothing changed: it took those files
    // out from under the later run, which was still recorded as applied
    // over a vanilla folder.
    let game_root = test_root("stacked_identical_cleanup_order");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("m.txt"), b"one").fixture("write payload");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
    ensure_state(&game_root).fixture("create state");
    let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
    write_test_mod_config(
        &config,
        "m",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/m",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );
    let earlier = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the earlier run");
    let later = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the later run");
    let deployed = game_root.join("modloader").join("m").join("m.txt");

    let refused = rollback_journal(Path::new(&earlier.journal), &game_root)
        .expect_err("a later run still counts on the earlier run's files")
        .to_string();

    let later_txid = Path::new(&later.journal)
        .file_stem()
        .and_then(OsStr::to_str)
        .fixture("the later run's id")
        .to_string();
    assert!(refused.contains(&later_txid), "the message names the run to clean up first: {refused}");
    assert!(deployed.is_file(), "the later run keeps its files");
    rollback_journal(Path::new(&later.journal), &game_root).fixture("clean up the later run");
    rollback_journal(Path::new(&earlier.journal), &game_root).fixture("then the earlier one");
    assert!(!deployed.exists(), "both runs are cleaned up");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
