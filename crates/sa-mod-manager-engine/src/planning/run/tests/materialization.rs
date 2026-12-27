//! Tests that a failed or interrupted materialization rolls back and is still recorded, and what it refuses before copying.

use crate::prelude::FixtureValue;
use super::super::materialize_profile_for_run;
use crate::prelude::*;
use super::*;

#[test]
fn materialize_profile_rolls_back_files_when_later_mod_fails()
{
    let game_root = test_root("materialize_rollback");
    let first_source = game_root.join("sources").join("first");
    let second_source = game_root.join("sources").join("second");
    let first_config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("first")
        .join("mod.json");
    let second_config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("second")
        .join("mod.json");

    fs::create_dir_all(first_source.join("payload")).expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(second_source.join("payload")).expect("the test fixture is created before this assertion reads it");
    fs::write(first_source.join("payload").join("first.txt"), "first").expect("the test fixture is created before this assertion reads it");
    fs::write(second_source.join("payload").join("second.txt"), "second").expect("the test fixture is created before this assertion reads it");

    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    write_test_mod_config(
        &first_config,
        "first",
        &first_source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/first",
        },
    );
    write_test_mod_config(
        &second_config,
        "second",
        &second_source,
        TestModConfigRoot {
            source: "payload",
            target: "../bad",
        },
    );
    write_test_profile(&game_root, &first_config, &second_config);

    let result = materialize_profile_for_run(&game_root, "default");

    assert!(result.is_err());
    assert!(
        !game_root
            .join("modloader")
            .join("first")
            .join("first.txt")
            .exists()
    );
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_run_that_dies_after_copying_is_still_recorded_as_applied()
{
    // The deploy history recorded a run only once its materialization
    // returned. A run that died part way (the process killed, the machine
    // down) had copied and journaled mod files, but nothing said it was in
    // the game folder: gc could prune its journal and the backups of the
    // originals, and installs, adopt and baselines went on over its files.
    let game_root = test_root("run_dies_after_copy");
    let first_source = game_root.join("sources").join("first");
    let second_source = game_root.join("sources").join("second");
    let config = |id: &str| {
        return game_root.join(".sa-mod-manager").join("mods").join(id).join("mod.json");
    };
    fs::create_dir_all(first_source.join("payload")).expect("the first mod's files");
    fs::create_dir_all(second_source.join("payload")).expect("the second mod's files");
    fs::write(first_source.join("payload").join("first.txt"), "first").expect("the first mod's file");
    fs::write(second_source.join("payload").join("second.txt"), "second").expect("the second mod's file");
    ensure_state(&game_root).expect("the state folder");
    write_test_mod_config(
        &config("first"),
        "first",
        &first_source,
        TestModConfigRoot { source: "payload", target: "modloader/first" },
    );
    write_test_mod_config(
        &config("second"),
        "second",
        &second_source,
        TestModConfigRoot { source: "payload", target: "modloader/second" },
    );
    write_test_profile(&game_root, &config("first"), &config("second"));

    super::super::CRASH_AFTER_COPY.with(|flag| flag.set(true));
    let died = std::panic::catch_unwind(|| materialize_profile_for_run(&game_root, "default"));
    super::super::CRASH_AFTER_COPY.with(|flag| flag.set(false));

    assert!(died.is_err(), "the run died part way");
    assert!(
        game_root.join("modloader").join("first").join("first.txt").is_file(),
        "its copies are in the game folder"
    );
    assert_eq!(
        crate::planning::deploy_history::applied_runs(&game_root).len(),
        1,
        "the run in the game folder is recorded as applied"
    );
    remove_directory_if_exists(&game_root).expect("remove the fixture");
}

#[test]
fn materialize_profile_rejects_duplicate_enabled_mod_ids()
{
    let game_root = test_root("materialize_duplicate_profile_id");
    let source = game_root.join("sources").join("dup");
    let config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("dup")
        .join("mod.json");
    fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
    fs::write(source.join("payload").join("file.txt"), "payload").expect("the test fixture is created before this assertion reads it");
    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    write_test_mod_config(
        &config,
        "dup",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/dup",
        },
    );
    write_profile_entries(
        &game_root,
        &[
            test_profile_entry("dup", TestModState::Enabled, FIRST_LOAD_ORDER, &config),
            test_profile_entry("dup", TestModState::Enabled, SECOND_LOAD_ORDER, &config),
        ],
    );

    let err = materialize_profile_for_run(&game_root, "default")
        .unwrap_err()
        .to_string();

    assert!(err.contains("dup") && err.contains("more than once"), "{err}");
    assert!(!game_root.join("modloader").join("dup").exists());
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn materialize_profile_rejects_missing_enabled_mod_config_before_copying()
{
    let game_root = test_root("materialize_missing_config");
    let missing_config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("missing")
        .join("mod.json");
    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    write_profile_entries(
        &game_root,
        &[test_profile_entry("missing", TestModState::Enabled, FIRST_LOAD_ORDER, &missing_config)],
    );

    let err = materialize_profile_for_run(&game_root, "default")
        .unwrap_err()
        .to_string();

    // Preflight now blocks an enabled mod with an unreadable config before
    // materialization starts, instead of aborting mid-copy.
    assert!(err.contains("no readable mod.json"));
    assert!(!game_root.join("modloader").join("missing").exists());
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_failed_copy_rolls_back_the_files_already_copied()
{
    #[cfg(windows)]
    use std::os::windows::fs::OpenOptionsExt;
    let game_root = test_root("run_copy_failure_rollback");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("the test fixture is created before this assertion reads it");
    fs::write(source.join("payload").join("a.txt"), b"new-a").fixture("the test fixture is created before this assertion reads it");
    fs::write(source.join("payload").join("b.txt"), b"new-b").fixture("the test fixture is created before this assertion reads it");
    let destination = game_root.join("modloader").join("m");
    fs::create_dir_all(&destination).fixture("the test fixture is created before this assertion reads it");
    fs::write(destination.join("a.txt"), b"old-a").fixture("the test fixture is created before this assertion reads it");
    fs::write(destination.join("b.txt"), b"old-b").fixture("the test fixture is created before this assertion reads it");
    // A file another process holds open without sharing (a running game
    // or tool) cannot be replaced, so the copy fails after `a.txt`.
    let lock = {
        let locked = destination.join("b.txt");
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&locked)
            .fixture("hold the original open without sharing")
    };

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

    let error = materialize_profile_for_run(&game_root, "default")
        .expect_err("writing over a locked destination fails the run")
        .to_string();
    drop(lock);
    assert!(
        !error.contains("preflight"),
        "the run reached the copy stage: {error}"
    );
    let journals = game_root.join(".sa-mod-manager").join("journals");
    let attempted = fs::read_dir(&journals)
        .fixture("the test fixture is created before this assertion reads it")
        .flatten()
        .filter_map(|entry| fs::read_to_string(entry.path()).ok())
        .any(|text| text.contains("a.txt"));
    assert!(attempted, "the journal records the attempted copy");

    assert_eq!(
        fs::read(destination.join("a.txt")).fixture("the test fixture is created before this assertion reads it"),
        b"old-a",
        "an earlier copied file is restored by the rollback"
    );
    assert_eq!(
        fs::read(destination.join("b.txt")).fixture("the test fixture is created before this assertion reads it"),
        b"old-b",
        "the locked original is untouched"
    );
    for entry in fs::read_dir(&destination).fixture("the test fixture is created before this assertion reads it").flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        assert!(!name.ends_with(".sa-tmp"), "staged copy left behind: {name}");
    }

    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn a_failure_after_the_mods_are_copied_rolls_the_run_back()
{
    // Steps after the copies (journaling preflight overrides, the final
    // journal sync, reading launch settings) returned their error as is:
    // the game folder stayed modded and nothing said which journal undoes
    // it. Any failure once copying has begun must roll the run back.
    let game_root = test_root("run_fail_after_copy");
    single_payload_mod(&game_root, &[("a.txt", b"modded")]);
    let deployed = game_root.join("modloader").join("m").join("a.txt");
    fs::create_dir_all(deployed.parent().fixture("parent")).fixture("create fixture");
    fs::write(&deployed, b"original").fixture("write fixture");

    super::super::FAIL_AFTER_COPY.with(|flag| flag.set(true));
    let result = materialize_profile_for_run(&game_root, "default");
    super::super::FAIL_AFTER_COPY.with(|flag| flag.set(false));

    assert!(result.is_err(), "the injected failure is reported");
    assert_eq!(
        fs::read(&deployed).fixture("read"),
        b"original",
        "the game folder is restored"
    );
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn a_run_refuses_while_an_interrupted_install_awaits_recovery()
{
    // A crashed permanent install leaves install.lock and a half-applied
    // game folder. A run over it would back up half-installed files as
    // originals, and recovering the install would then conflict with it.
    let game_root = test_root("run_over_interrupted_install");
    single_payload_mod(&game_root, &[("a.txt", b"a")]);
    let journal = game_root
        .join(".sa-mod-manager")
        .join("journals")
        .join("tx-dead.journal");
    fs::create_dir_all(journal.parent().fixture("parent")).fixture("create fixture");
    fs::write(&journal, "version=1\n").fixture("write fixture");
    fs::write(
        game_root.join(".sa-mod-manager").join("install.lock"),
        format!(
            "version=1\ntxid=tx-dead\njournal={}\npid={}\n",
            escape_value(&journal.display().to_string()),
            u32::MAX
        ),
    )
    .fixture("write the interrupted install's lock");

    let error = materialize_profile_for_run(&game_root, "default")
        .expect_err("a run waits for the interrupted install to be recovered")
        .to_string();
    assert!(error.contains("recover"), "the refusal names the way out: {error}");
    assert!(!game_root.join("modloader").join("m").exists(), "nothing was materialized");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

pub(super) fn write_test_profile(game_root: &Path, first_config: &Path, second_config: &Path)
{
    write_profile_entries(
        game_root,
        &[
            test_profile_entry("first", TestModState::Enabled, FIRST_LOAD_ORDER, first_config),
            test_profile_entry("second", TestModState::Enabled, SECOND_LOAD_ORDER, second_config),
        ],
    );
}
