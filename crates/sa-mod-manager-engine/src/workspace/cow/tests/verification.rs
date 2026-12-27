//! Tests of full and fast verification: edited overlays, winning entries, volatile files and unexpected executable content.

use crate::model::CowEntryKind;
use crate::prelude::FixtureValue;
use super::*;

#[test]
fn verify_reports_an_edited_overlay()
{
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    fs::write(environment_root(&root, "p").join("data").join("mod.dat"), b"tampered")
        .fixture("tamper");
    let verify = verify_environment(&root, "p").fixture("verify");
    assert!(!verify.ok);
    assert!(verify.changed.contains(&"data/mod.dat".to_string()));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn verify_uses_the_winning_overlay_and_retires_shadowed_base_entries()
{
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    let mut manifest = read_manifest(&root, "p")
        .fixture("read manifest")
        .fixture("manifest");
    let winner = manifest
        .overlay
        .iter()
        .find(|entry| entry.path == "data/mod.dat")
        .fixture("winner entry")
        .clone();
    let mut loser = winner.clone();
    loser.sha256 = Some("sha256:deadbeef".to_string());
    loser.mod_id = Some("lost-provider".to_string());
    // Record the losing provider ahead of the winner, as build order does.
    manifest.overlay.insert(0, loser);
    // A base file with the same target was replaced by the overlay; its
    // original identity must not be verified against the winner either.
    manifest.base.push(CowEntry {
        path: "data/mod.dat".to_string(),
        kind: CowEntryKind::Copy,
        bytes: 1,
        modified_unix: 1,
        nlink: None,
        sha256: Some("sha256:deadbeef".to_string()),
        mod_id: None,
    });
        let manifest_path_value_3 = manifest_path(&root, "p");
    fs::write(
        manifest_path_value_3,
        serde_json::to_string_pretty(&manifest).fixture("serialize manifest"),
    )
    .fixture("write manifest");
    let verify = verify_environment(&root, "p").fixture("verify");
    assert!(verify.ok, "changed: {:?}", verify.changed);
    assert!(verify.changed.is_empty());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn verify_ignores_logs_and_crash_dumps_the_game_writes()
{
    let root = fixture();
    fs::write(root.join("game.log"), b"first session").fixture("write base log");
    fs::write(root.join("crash.dmp"), b"first dump").fixture("write base dump");
    fs::write(root.join("juiced.ini"), b"[Main]\nFPS=0").fixture("write game config");
    fs::write(root.join("debug.txt"), b"first run").fixture("write debug log");
    build_environment(&root, "p").fixture("build");
    let env = environment_root(&root, "p");
    fs::write(env.join("game.log"), b"second session").fixture("append log");
    fs::write(env.join("crash.dmp"), b"second dump").fixture("replace dump");
    fs::write(env.join("juiced.ini"), b"[Main]\nFPS=1").fixture("rewrite game config");
    fs::write(env.join("debug.txt"), b"second run").fixture("append debug log");
    let verify = verify_environment(&root, "p").fixture("verify");
    assert!(verify.ok, "changed: {:?}", verify.changed);
    assert!(verify.changed.is_empty());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_file_the_games_own_loader_runs_is_executable_content()
{
    use super::super::verification::is_unsafe_runtime_file;
    let root = crate::test_support::test_fixture_root("declared-executable-extensions");
    let game = crate::test_support::StubGame {
        id: "crate-game",
        operations: &["propose_operations"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities: &[("compatibility", "[content]\nexecutable_extensions = [\"crx\"]\n")],
    };
    game.write(&root);
    assert!(!is_unsafe_runtime_file("hooks/doors.crx"));
    let loaded = crate::test_support::AddedPackages::load(&root);
    assert!(is_unsafe_runtime_file("hooks/Doors.CRX"));
    drop(loaded);
    for shipped in ["CLEO/speedo.cs", "CLEO/cleo_plugins/files.cleo", "client.sf"]
    {
        assert!(is_unsafe_runtime_file(shipped), "{shipped}");
    }
    crate::test_support::remove_fixture_tree(&root);
}

#[test]
fn unexpected_executable_content_blocks_verification()
{
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    let injected = environment_root(&root, "p").join("evil.asi");
    fs::write(&injected, b"payload").fixture("inject");
    let verify = verify_environment(&root, "p").fixture("verify");
    assert!(!verify.ok);
    assert_eq!(verify.unsafe_unexpected, vec!["evil.asi".to_string()]);
    assert!(verify.unexpected.contains(&"evil.asi".to_string()));
    assert!(verify
        .notes
        .iter()
        .any(|note| note.contains("block verification")));

    // A log/cache file is reported but does not block.
    fs::remove_file(&injected).fixture("remove injected");
    fs::write(
        environment_root(&root, "p").join("game.log"),
        b"log",
    )
    .fixture("log");
    let verify = verify_environment(&root, "p").fixture("verify");
    assert!(verify.ok);
    assert_eq!(verify.unsafe_unexpected.len(), 0);
    assert!(verify.unexpected.contains(&"game.log".to_string()));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn fast_verification_accepts_a_touched_but_unchanged_environment()
{
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    let path = environment_root(&root, "p").join("data").join("mod.dat");
    let file = fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .fixture("open overlay");
    file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(SAMPLE_MTIME_SKEW_SECS))
        .fixture("touch overlay");
    let report = verify_environment_fast(&root, "p").fixture("fast verify");
    assert!(report.ok, "changed: {:?}", report.changed);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn fast_verification_hashes_a_same_size_change_when_the_mtime_moved()
{
    let root = fixture();
    build_environment(&root, "p").fixture("build");
    let path = environment_root(&root, "p").join("data").join("mod.dat");
    let mut tampered = fs::read(&path).fixture("read overlay");
    *tampered.first_mut().fixture("the overlay's first byte") ^= SAMPLE_TAMPER_XOR;
    fs::write(&path, &tampered).fixture("tamper same size");
    let file = fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .fixture("open overlay");
    file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(SAMPLE_MTIME_SKEW_SECS))
        .fixture("touch overlay");
    let report = verify_environment_fast(&root, "p").fixture("fast verify");
    assert!(!report.ok);
    assert!(report.changed.iter().any(|entry| entry == "data/mod.dat"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn settings_the_game_and_its_plugins_save_do_not_stop_the_next_launch()
{
    // ReShade rewrites ReShade.ini and the active preset as the player
    // tunes it, ENB saves enbseries.ini from its menu, and a plugin saves
    // its own ini (a windowed-mode ASI on exit). Verification hashed each
    // one as an invariant, so after one session the environment no longer
    // verified, every launch refused it, and only a rebuild (which threw
    // the settings away) started the game again. An ASI loader's own ini
    // decides what code loads and nothing a session runs rewrites it, so it
    // still counts.
    let root = fixture();
    fs::create_dir_all(root.join("scripts")).fixture("create scripts");
    let settings = ["ReShade.ini", "MyPreset.ini", "enbseries.ini", "scripts/wndmode.ini"];
    for name in settings
    {
        fs::write(root.join(name), b"[Settings]\nValue=0\n").fixture("write a settings file");
    }
    fs::write(root.join("dinput8.ini"), b"[globalsets]\nloadplugins=1\n").fixture("write the loader ini");
    build_environment(&root, "p").fixture("build");
    let env = environment_root(&root, "p");
    for name in settings
    {
        fs::write(env.join(name), b"[Settings]\nValue=1\n").fixture("save settings in game");
    }

    let verify = verify_environment(&root, "p").fixture("verify");
    assert!(verify.ok, "changed: {:?}", verify.changed);
    let quick = verify_environment_fast(&root, "p").fixture("verify before launch");
    assert!(quick.ok, "the launch check passes: {:?}", quick.changed);

    fs::write(env.join("dinput8.ini"), b"[globalsets]\nloadplugins=0\n").fixture("edit the loader ini");
    let verify = verify_environment(&root, "p").fixture("verify");
    assert!(!verify.ok, "the loader ini is still an invariant");
    assert_eq!(verify.changed, vec!["dinput8.ini".to_string()]);
    fs::remove_dir_all(&root).fixture("remove fixture");
}
