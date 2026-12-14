//! Tests of a managed native launch cleaning up after a game a launcher handed off to.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use super::*;

#[cfg(windows)]
#[test]
fn a_managed_native_launch_cleans_up_after_the_game_a_launcher_handed_off_to()
{
    // A native launch with managed saves cleaned its run up as soon as
    // the process it started exited. A launcher, or a game Steam or the
    // Rockstar launcher restarts, exits at once while the game runs on:
    // its mods were taken away under it. Here the started executable
    // exits at once and the game (a copy of cmd waiting on ping, under
    // the same name) is already running.
    let root = test_root("ui_managed_native_handoff");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).fixture("game");
    let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    fs::copy(&shell, game_root.join("gta_sa.exe")).fixture("the stand-in game");
    let package = root.join("Pack");
    let script = package.join("CLEO").join("pack.cs");
    fs::create_dir_all(script.parent().fixture("CLEO")).fixture("create CLEO");
    fs::write(&script, b"script").fixture("the mod");
    let options = CommandOptions {
        game_root: game_root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    crate::workspace::import_package_with_options(
        &package,
        &options,
        crate::workspace::OptionSelection::DeclaredOnly,
        crate::workspace::RootRefresh::Keep,
    )
    .fixture("import");
    let config = state_directory(&game_root).join("mods").join(package_id(&package)).join("mod.json");
    crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
    // The game executable itself is started and exits at once, as one
    // Steam or the Rockstar launcher restarts does.
    crate::workspace::set_profile_launch_args(
        &game_root,
        "default",
        vec!["/C".to_string(), "exit".to_string(), "0".to_string()],
    )
    .fixture("launch args");
    let saves = root.join("saves");
    fs::create_dir_all(&saves).fixture("saves");
    fs::write(saves.join("GTASAsf1.b"), b"save").fixture("a save");
    let roots = [crate::workspace::SaveRootSource { label: "saves", path: &saves }];
    crate::workspace::create_save_set(&game_root, "main", None, crate::workspace::NewSaveSetSource::Live(&roots))
        .fixture("save set");
    let session = crate::workspace::begin_save_session(crate::workspace::BeginSaveSession {
        game_root: &game_root,
        save_set: "main",
        revision: None,
        profile: "default",
        adapter: Some("gta-sa"),
        backend: "native",
        roots: &roots,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin the session");
    let mut game = Command::new(game_root.join("gta_sa.exe"))
        .args(["/C", "ping", "-n", "4", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .fixture("the game the launcher handed off to");

    let launched = super::super::run_native_session_launch(
        &game_root,
        "default",
        &crate::ui::san_andreas_mod_ui::NativeLaunchSettings::default(),
        &session.session_id,
    );
    let game_still_running = game.try_wait().fixture("check the game").is_none();
    game.wait().fixture("the game closes");

    launched.fixture("the launch");
    assert!(!game_still_running, "the run is cleaned up only once the game has closed");
    assert!(!game_root.join("CLEO").join("pack.cs").exists(), "and it is cleaned up");
    crate::workspace::end_save_session(&game_root, None, crate::workspace::LiveSaves::Restore)
        .fixture("end the session");
    // The stand-in game is a copied executable: Windows (or a scanner)
    // can hold it a moment after its process exits, so a single removal
    // failed the test now and then with "Access is denied".
    crate::test_support::remove_fixture_tree(&root);
}
