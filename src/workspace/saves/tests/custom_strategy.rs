//! A game whose save strategy is a package plugin: every save lookup asks it.

use crate::prelude::FixtureValue;
use crate::test_support::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};
use crate::workspace::{
    BeginSaveSession, DefaultSaveOrigin, SaveRootSource, active_session, begin_save_session,
    resolve_default_save, set_profile_save_set,
};
use super::*;

const SAVES: &str = "[saves]\nstrategy = \"seventh-saves\"\n";
const STRATEGIES: &str =
    "[[strategy]]\nid = \"seventh-saves\"\nconcern = \"saves\"\nplugin = \"seventh-game.stub\"\n";

/// A game whose plugin names `career.dat` its only save, and answers `other`
/// to any other question.
fn write_game(fixture: &Path, matches: &str, other: &str) -> PathBuf
{
    let game = StubGame {
        id: "seventh-game",
        operations: &["resolve_saves"],
        needle: r#""name":"career.dat""#,
        accepted: matches,
        refused: other,
        capabilities: &[("saves", SAVES), ("strategies", STRATEGIES)],
    };
    game.write(&fixture.join("packages"));
    let root = fixture.join("game");
    game.install(&root);
    return root;
}

/// A save folder holding the career and a newer file that is no save.
fn write_live_saves(fixture: &Path) -> PathBuf
{
    let live = fixture.join("live");
    fs::create_dir_all(&live).fixture("create the save folder");
    for (name, written_nanos) in
        [("career.dat", 1_700_000_000_000_000_000), ("settings.dat", 1_700_000_100_000_000_000)]
    {
        let path = live.join(name);
        fs::write(&path, name).fixture("write a file");
        crate::workspace::save_sets::set_file_mtime_nanos(&path, written_nanos)
            .fixture("date a file");
    }
    return live;
}

/// Store the live folder as the active revision of the default profile's set.
fn bind_stored_revision(game_root: &Path, live: &Path)
{
    let name = crate::workspace::read_active_profile(game_root);
    let profile = ProfileJson { name: name.clone(), ..Default::default() };
    crate::workspace::write_profile_json(game_root, &profile).fixture("write the profile");
    let roots = [SaveRootSource { label: "saves", path: live }];
    let source = crate::workspace::NewSaveSetSource::Live(&roots);
    crate::workspace::create_save_set(game_root, "main", None, source).fixture("create the set");
    set_profile_save_set(game_root, &name, Some("main")).fixture("bind the set");
}

#[test]
fn a_stored_save_is_found_through_a_custom_save_strategy()
{
    let fixture = test_fixture_root("custom-saves-vault");
    let game_root =
        write_game(&fixture, r#"{"matches":true,"slot":1}"#, r#"{"matches":false,"saves":[]}"#);
    let packages = AddedPackages::load(&fixture.join("packages"));
    bind_stored_revision(&game_root, &write_live_saves(&fixture));

    let save = resolve_default_save(&game_root)
        .fixture("the lookup answers")
        .fixture("the stored revision holds a save");
    assert_eq!(save.bytes, b"career.dat", "the plugin's save, not the newer file beside it");
    assert!(matches!(save.origin, DefaultSaveOrigin::Vault { .. }), "{:?}", save.origin);
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn a_stored_save_lookup_reports_a_save_strategy_that_fails()
{
    let fixture = test_fixture_root("custom-saves-failure");
    let game_root = write_game(&fixture, "{}", "{}");
    let packages = AddedPackages::load(&fixture.join("packages"));
    bind_stored_revision(&game_root, &write_live_saves(&fixture));

    let error = resolve_default_save(&game_root)
        .expect_err("a failing strategy is not `no save`")
        .to_string();
    assert!(error.contains("seventh-saves") && error.contains("matches"), "{error}");
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn a_launch_stops_when_the_save_strategy_cannot_tell_what_was_played()
{
    let fixture = test_fixture_root("custom-saves-session");
    let game_root = write_game(&fixture, "{}", "{}");
    let packages = AddedPackages::load(&fixture.join("packages"));
    let live = write_live_saves(&fixture);
    bind_stored_revision(&game_root, &live);
    fs::write(live.join("career.dat"), b"played outside").fixture("play outside a session");
    let roots = [SaveRootSource { label: "saves", path: &live }];

    let error = begin_save_session(BeginSaveSession {
        game_root: &game_root,
        save_set: "main",
        revision: None,
        profile: "p",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .expect_err("whether the change is progress is unknown")
    .to_string();
    assert!(error.contains("seventh-saves"), "{error}");
    assert_eq!(fs::read(live.join("career.dat")).fixture("read"), b"played outside");
    assert!(active_session(&game_root).is_none(), "nothing was begun");
    drop(packages);
    remove_fixture_tree(&fixture);
}

#[test]
fn scans_and_snapshots_take_the_files_a_custom_save_strategy_names()
{
    let fixture = test_fixture_root("custom-saves-scan");
    let answer = r#"{"saves":[{"path":"career.dat","slot":3}],"paths":["career.dat"]}"#;
    let game_root = write_game(&fixture, answer, answer);
    let packages = AddedPackages::load(&fixture.join("packages"));
    let live = write_live_saves(&fixture);
    let policy = resolve_save_policy(
        &game_root,
        "p",
        &SavePolicyOverrides {
            mode: Some(SaveBackupMode::Snapshot),
            save_root: Some(live.clone()),
            ..SavePolicyOverrides::default()
        },
    );

    let saves = scan_saves_for_rules(&live, policy.save_rules().as_ref()).fixture("scan");
    assert_eq!(saves.len(), 1);
    let save = saves.first().fixture("the save the strategy names");
    assert_eq!(save.name, "career.dat");
    assert_eq!(save.slot, Some(3));
    let snapshot = snapshot_saves(&game_root, "p", &policy, "test")
        .fixture("snapshot")
        .fixture("the folder holds a save");
    let names: Vec<&str> = snapshot.files.iter().map(|file| return file.name.as_str()).collect();
    assert_eq!(names, ["career.dat"]);
    drop(packages);
    remove_fixture_tree(&fixture);
}
