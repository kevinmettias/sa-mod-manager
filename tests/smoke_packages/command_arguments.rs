//! How commands resolve the mod ids, config paths and profile names they are given.

use std::fs;
use super::*;

/// `profile-json <name>` writes a skeleton profile. Run on an existing profile
/// it wrote the skeleton over it, wiping its mods, launch settings and rules.
#[test]
fn profile_json_never_overwrites_an_existing_profile()
{
    let root = temp_root("profile-json-existing");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    run(&root, &["profile-json", "racing", &game]);
    let path = root
        .join(".sa-mod-manager")
        .join("profiles")
        .join("racing.json");
    let mut profile: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read profile")).expect("parse profile");
    profile
        .as_object_mut()
        .expect("profile object")
        .insert("launch_args".to_string(), serde_json::json!(["-windowed"]));
    fs::write(&path, profile.to_string()).expect("write profile");

    let failure = run_expect_failure(&root, &["profile-json", "racing", &game]);

    let message = String::from_utf8_lossy(&failure.stderr);
    assert!(message.contains("already exists"), "{message}");
    let after: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read profile")).expect("parse profile");
    assert_eq!(after.pointer("/launch_args"), Some(&serde_json::json!(["-windowed"])));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_mistyped_mod_id_is_named_not_reported_as_a_missing_file()
{
    // Commands that read a mod's config by the id typed answered a typo
    // with the operating system's error ("i/o error: open
    // ...\mods\nosuch\mod.json: The system cannot find the path specified.
    // (os error 3)"), where `mod info` and `mod remove` say which mod is not
    // imported.
    let root = temp_root("mistyped_mod_id");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    let output = root.join("out.wrap").display().to_string();
    let commands: [&[&str]; 6] = [
        &["mod", "version", "nosuch"],
        &["update", "source", "nosuch", "--kind", "manual", "--latest", "1"],
        &["wrap", "export", "nosuch", "--output", &output],
        &["bootstrap-install", "nosuch"],
        &["review", "nosuch", "approved"],
        &["mod", "compat", "nosuch"],
    ];
    for command in commands
    {
        let mut arguments = command.to_vec();
        arguments.extend(["--game", game.as_str()]);
        let refused = run_expect_failure(&root, &arguments);
        let message = String::from_utf8_lossy(&refused.stderr);
        assert!(message.contains("no imported mod `nosuch`"), "{command:?}: {message}");
        assert!(!message.contains("os error"), "{command:?}: {message}");
    }
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_mod_config_added_by_a_relative_path_is_found_from_any_folder()
{
    // profile-add stored the config path as typed. A relative path then
    // named a file relative to wherever the next command ran, so a run
    // started from another folder could not find the mod's config.
    let root = temp_root("relative_mod_config");
    let game_root = root.join("game");
    fs::create_dir_all(&game_root).expect("create game");
    fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = game_root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let configs = root.join("configs");
    let source = configs.join("handmade");
    make_payload(&source, "handmade.asi");
    let config = serde_json::json!({
        "version": 1,
        "id": "handmade",
        "package": source.display().to_string(),
        "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{"source": "payload", "target": ".", "kind": "asi", "enabled": true, "optional": false}]
    });
    fs::write(configs.join("handmade.json"), config.to_string()).expect("write config");
    run(&configs, &["profile-add", "default", "handmade.json", "--game", &game]);

    run(&root, &["prepare-run", "default", "--game", &game]);

    assert!(game_root.join("handmade.asi").is_file(), "the mod deploys from another folder");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn profile_add_takes_an_imported_mod_id_like_the_other_profile_commands()
{
    // profile-enable, profile-remove and the rest name a mod by its id;
    // profile-add took only a mod.json path and answered an id with "mod
    // config <id> does not exist", though the mod was imported.
    let root = temp_root("profile_add_by_id");
    let game = root.display().to_string();
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &game]);
    let source = root.join("source");
    make_payload(&source, "byid.asi");
    write_mod_config(&root, "byid", &source, ".", "asi");

    run(&root, &["profile-add", "default", "byid", "--game", &game]);

    let profile = fs::read_to_string(root.join(".sa-mod-manager").join("profiles").join("default.json"))
        .expect("read profile");
    assert!(profile.contains("\"byid\""), "{profile}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
