//! Tests of `prepare-run`: launch-target checks, the report, a managed launch and its cleanup.

use crate::prelude::FixtureValue;
use super::super::{prepare_run, PrepareRunOptions};
use crate::prelude::*;
use super::*;

#[cfg(windows)]
#[test]
fn a_failed_cleanup_is_reported_even_when_the_game_exits_with_an_error()
{
    // The "game" (cmd.exe as the profile's launcher) deletes the run's
    // backups, so the rollback cannot put the original back, then exits
    // with 3. The user must hear that the folder is still modded, and
    // where the journal is, not only that the game failed.
    let game_root = test_root("launch_cleanup_failure");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).expect("create fixture");
    fs::write(source.join("payload").join("m.txt"), "m").expect("write fixture");
    ensure_state(&game_root).expect("create state");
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
    let mod_folder = game_root.join("modloader").join("m");
    fs::create_dir_all(&mod_folder).expect("create the mod folder");
    fs::write(mod_folder.join("m.txt"), "original").expect("a file the run backs up");
    let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    crate::workspace::set_profile_launch_executable(&game_root, "default", Some(shell))
        .expect("set launcher");
    crate::workspace::set_profile_launch_args(
        &game_root,
        "default",
        vec!["/C".to_string(), r"rmdir /s /q .sa-mod-manager\backups&exit 3".to_string()],
    )
    .expect("set launch args");

    let error = prepare_run(
        &game_root,
        "default",
        PrepareRunOptions {
            launch: true,
            ..Default::default()
        },
    )
    .expect_err("the game failed and the cleanup failed")
    .to_string();

    assert!(error.contains("cleanup"), "the failed cleanup is reported: {error}");
    assert!(error.contains(".journal"), "the journal to retry is named: {error}");
    remove_directory_if_exists(&game_root).expect("remove fixture");
}

#[test]
fn prepare_run_rejects_an_unknown_variant_before_materializing()
{
    let game_root = test_root("prepare_unknown_variant");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
    fs::write(source.join("payload").join("m.txt"), "m").expect("the test fixture is created before this assertion reads it");
    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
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
    set_profile_variant(&game_root, "default", Some("bogus".to_string()))
        .expect("the test fixture is created before this assertion reads it");

    let err = prepare_run(
        &game_root,
        "default",
        PrepareRunOptions {
            launch: true,
            ..Default::default()
        },
    )
    .unwrap_err()
    .to_string();

    assert!(err.contains("bogus"));
    // Nothing was copied: the variant is rejected before materialization.
    assert!(!game_root.join("modloader").exists());
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn prepare_run_reports_the_journal_for_a_materializing_run()
{
    let game_root = test_root("prepare_report");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
    fs::write(source.join("payload").join("m.txt"), "m").expect("the test fixture is created before this assertion reads it");
    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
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

    let report = prepare_run(&game_root, "default", PrepareRunOptions::default())
        .expect("a materializing prepare run succeeds");

    assert_eq!(report.profile, "default");
    assert!(!report.launched);
    assert!(report.overrides.is_empty());
    assert!(report.launch_args.is_empty());
    assert!(
        Path::new(&report.journal).is_file(),
        "the report names the journal it left in place: {}",
        report.journal
    );
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_run_left_for_a_manual_launch_names_the_modloader_argument_it_needs()
{
    // `prepare-run` without --launch or --activate wrote the profile's
    // ModLoader section (priorities, IgnoreMods) and said only "launch the
    // game". Started from Steam or its own exe, ModLoader kept its active
    // profile, and none of the run's ModLoader settings applied.
    for activation in [Activation::LeaveInactive, Activation::Activate]
    {
        let game_root = test_root("manual_launch_modprof");
        single_payload_mod(&game_root, &[("a.dff", b"a")]);
        let options = PrepareRunOptions {
            activate: matches!(activation, Activation::Activate),
            ..Default::default()
        };

        let prepared = prepare_run(&game_root, "default", options).fixture("prepare");

        let rules = crate::planning::LoaderRules::of_game(&game_root);
        let managed = rules.profiles().fixture("the loader keeps profiles").managed_name("default");
        let needed = match activation
        {
            Activation::LeaveInactive => vec!["-modprof".to_string(), managed],
            Activation::Activate => Vec::new(),
        };
        assert_eq!(prepared.loader_launch_args, needed);
        let journal = PathBuf::from(&prepared.journal);
        crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }
}

#[test]
fn a_launch_that_hands_the_game_off_is_cleaned_up_after_the_game()
{
    // Steam and the Rockstar launcher restart a game started directly,
    // and a launcher starts the game and exits: the process a launch
    // started is not the game. The run was rolled back as soon as that
    // process exited, under the game still starting. Here the game (a
    // copy of cmd waiting about three seconds on ping) is already running
    // from the game folder when the launched process exits at once.
    let game_root = test_root("launch_handoff");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
    let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    fs::copy(&shell, game_root.join("gta_sa.exe")).fixture("the stand-in game");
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
            target: "modloader/m",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );
    crate::workspace::set_profile_launch_executable(&game_root, "default", Some(shell))
        .fixture("set launcher");
    crate::workspace::set_profile_launch_args(
        &game_root,
        "default",
        vec!["/C".to_string(), "exit".to_string(), "0".to_string()],
    )
    .fixture("set launch args");
    let started = Instant::now();
    let mut game = Command::new(game_root.join("gta_sa.exe"))
        .args(["/C", "ping", "-n", "4", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .fixture("the game the launcher handed off to");

    prepare_run(
        &game_root,
        "default",
        PrepareRunOptions {
            launch: true,
            ..Default::default()
        },
    )
    .fixture("launch");

    assert!(
        // literal: allow: the fixture value is the specimen under judgment
        started.elapsed() >= Duration::from_secs(2),
        "the run was cleaned up {:?} after the launch, before the game closed",
        started.elapsed()
    );
    assert!(!game_root.join("modloader").join("m").join("m.txt").exists(), "and it was cleaned up");
    game.wait().fixture("the game has closed");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn prepare_run_defaults_to_materialize_only()
{
    let options = PrepareRunOptions::default();
    assert!(!options.launch, "prepare-run must not auto-launch by default");
    assert!(options.writes_loader_profile);
}

#[cfg(windows)]
#[test]
fn a_launch_cleans_up_a_run_an_earlier_session_left_applied()
{
    // A session that closed before it rolled its run back left the run in
    // the game folder; the next launch stacked on it and played with its mods.
    let game_root = test_root("launch_recovers_abandoned_run");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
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
            target: "modloader/m",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );
    let abandoned = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the abandoned run");
    assert!(game_root.join("modloader").join("m").join("m.txt").exists(), "the run is applied");
    let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    crate::workspace::set_profile_launch_executable(&game_root, "default", Some(shell)).fixture("set launcher");
    crate::workspace::set_profile_launch_args(
        &game_root,
        "default",
        vec!["/C".to_string(), "exit".to_string(), "0".to_string()],
    )
    .fixture("set launch args");

    prepare_run(
        &game_root,
        "default",
        PrepareRunOptions {
            launch: true,
            ..Default::default()
        },
    )
    .fixture("launch");

    assert!(
        crate::planning::applied_runs(&game_root).is_empty(),
        "the abandoned run {} was taken out: {:?}",
        abandoned.journal,
        crate::planning::applied_runs(&game_root)
    );
    assert!(!game_root.join("modloader").join("m").join("m.txt").exists(), "none of its mods remain");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[cfg(windows)]
#[test]
fn a_launch_leaves_an_applied_run_alone_while_the_game_runs_from_the_folder()
{
    // A run prepared for a manual launch is applied while the game plays it,
    // and holds no lock; taking it out would pull its files from under the game.
    let game_root = test_root("launch_spares_a_played_run");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
    let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    fs::copy(&shell, game_root.join("gta_sa.exe")).fixture("the stand-in game");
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
            target: "modloader/m",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );
    prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the run left for a manual launch");
    crate::workspace::set_profile_launch_executable(&game_root, "default", Some(shell)).fixture("set launcher");
    crate::workspace::set_profile_launch_args(
        &game_root,
        "default",
        vec!["/C".to_string(), "exit".to_string(), "0".to_string()],
    )
    .fixture("set launch args");
    let mut game = Command::new(game_root.join("gta_sa.exe"))
        .args(["/C", "ping", "-n", "6", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .fixture("the game playing the run");

    let error = prepare_run(
        &game_root,
        "default",
        PrepareRunOptions {
            launch: true,
            ..Default::default()
        },
    )
    .expect_err("the launch stops while the game plays the run")
    .to_string();

    assert!(error.contains("running"), "the running game is named: {error}");
    assert_eq!(crate::planning::applied_runs(&game_root).len(), 1, "the played run stays applied");
    assert!(game_root.join("modloader").join("m").join("m.txt").exists(), "with its files");
    let _ = game.kill();
    game.wait().fixture("the game has closed");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
