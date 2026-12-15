//! Live folders and dev links: a folder backing a mod deploys in place, is never copied in again, and the game is never a source.

use std::fs;
use super::*;

/// A live folder that already backs a mod deploys in place. Importing it a
/// second time must not copy the folder into the library (a second managed
/// revision beside it); the preview reports the stored roots and never invites
/// a refresh that would relocate or duplicate the folder.
#[test]
fn a_live_folder_mod_is_not_copied_into_the_library_again()
{
    let root = temp_root("live-folder-guard");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let live = root.join("modloader").join("Live Mod");
    fs::create_dir_all(&live).expect("create live folder");
    fs::write(live.join("live.cs"), b"script").expect("write live file");
    // The first import of a live folder is allowed and copies it into the library.
    run(&root, &["import", &live.display().to_string(), "--game", &game]);
    let copied = root
        .join(".sa-mod-manager")
        .join("library")
        .join("live_mod")
        .join("source")
        .join("live.cs");
    assert_eq!(fs::read(&copied).expect("read copied"), b"script");

    fs::write(live.join("live.cs"), b"edited").expect("edit live file");
    let failure = run_expect_failure(&root, &["import", &live.display().to_string(), "--game", &game]);
    let message = String::from_utf8_lossy(&failure.stderr);
    assert!(message.contains("live folder of the imported mod"), "{message}");
    assert_eq!(
        fs::read(&copied).expect("read copied"),
        b"script",
        "the library copy is not re-staged"
    );

    let preview = run(
        &root,
        &["import", &live.display().to_string(), "--game", &game, "--dry-run"],
    );
    let preview = String::from_utf8_lossy(&preview.stdout);
    assert!(preview.contains("deploy it in place"), "{preview}");
    assert!(preview.contains("mod `live_mod`"), "{preview}");
    assert!(!preview.contains("--refresh-roots"), "{preview}");

    // A stored root whose source no longer exists in the live folder is named.
    let config_path = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("live_mod")
        .join("mod.json");
    let config_text = fs::read_to_string(&config_path).expect("read config");
    let mut config: serde_json::Value =
        serde_json::from_str(&config_text).expect("parse config");
    *config
        .pointer_mut("/install_roots/0/source")
        .expect("the first root's source") = serde_json::Value::String("gone".to_string());
    fs::write(
        &config_path,
        serde_json::to_string_pretty(&config).expect("serialize config"),
    )
    .expect("write config");
    let preview = run(
        &root,
        &["import", &live.display().to_string(), "--game", &game, "--dry-run"],
    );
    let preview = String::from_utf8_lossy(&preview.stdout);
    assert!(preview.contains("missing source: gone"), "{preview}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_live_folder_imported_by_a_relative_path_is_still_recognized_from_another_folder()
{
    // The package path was recorded as typed. A live folder imported as
    // `modloader\Live Mod` from the game folder was later resolved against
    // whatever folder the next import ran from, so importing it again from
    // anywhere else no longer saw it was the mod's live folder and copied it
    // into the library a second time.
    let root = temp_root("live-folder-relative");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let live = root.join("modloader").join("Live Mod");
    fs::create_dir_all(&live).expect("create live folder");
    fs::write(live.join("live.cs"), b"script").expect("write live file");
    run(&root, &["import", "modloader\\Live Mod", "--game", &game]);
    let copied = root
        .join(".sa-mod-manager")
        .join("library")
        .join("live_mod")
        .join("source")
        .join("live.cs");
    assert_eq!(fs::read(&copied).expect("read copied"), b"script");

    fs::write(live.join("live.cs"), b"edited").expect("edit live file");
    let elsewhere = root.parent().expect("the fixture sits in a folder");
    let failure = run_expect_failure(elsewhere, &["import", &live.display().to_string(), "--game", &game]);

    let message = String::from_utf8_lossy(&failure.stderr);
    assert!(message.contains("live folder of the imported mod"), "{message}");
    assert_eq!(fs::read(&copied).expect("read copied"), b"script", "the library copy is not re-staged");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn dev_link_takes_the_targets_a_root_can_have_and_never_the_game_as_its_source()
{
    // `dev-link --target .` (an ASI under development, which loads from the
    // game folder) was refused as "compose target `.` names no file", while
    // `--target C:/Windows` and `--target .sa-mod-manager/profiles` were
    // accepted, for every later run to refuse or skip. A source of the game
    // folder itself, or of the manager's state, was accepted too: a run
    // would copy the whole game, its journals and backups included, into
    // the target folder.
    let root = temp_root("dev_link_paths");
    let game = root.join("game");
    fs::create_dir_all(&game).expect("create game");
    fs::write(game.join("gta_sa.exe"), b"exe").expect("write exe");
    let game_text = game.display().to_string();
    run(&root, &["init", "--game", &game_text]);
    let work = root.join("work").join("Plugin");
    fs::create_dir_all(&work).expect("create work folder");
    fs::write(work.join("plugin.asi"), b"asi").expect("write plugin");
    let work_text = work.display().to_string();

    run(&root, &["dev-link", &work_text, "--profile", "default", "--target", ".", "--id", "rootplugin", "--game", &game_text]);

    for target in ["C:/Windows", ".sa-mod-manager/profiles"]
    {
        run_failing(&root, &["dev-link", &work_text, "--profile", "default", "--target", target, "--id", "bad", "--game", &game_text]);
    }
    let state = game.join(".sa-mod-manager").display().to_string();
    for source in [&game_text, &state]
    {
        run_failing(&root, &["dev-link", source, "--profile", "default", "--target", "CLEO", "--id", "self", "--game", &game_text]);
    }
    let plan = run(&root, &["plan-run", "default", "--game", &game_text]);
    let plan = String::from_utf8_lossy(&plan.stdout);
    assert!(plan.contains("would copy: 1 file(s)"), "only the plugin deploys: {plan}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
