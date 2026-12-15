//! GTA IV deploys: plugins, `ScriptHookDotNet` scripts, update overlays and adopting a live install.

use std::fs;
use serde_json::Value;
use super::*;

#[test]
fn gta_iv_plugin_deploy_and_cleanup()
{
    let root = temp_root("gtaiv");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    run(&root, &["init", "--game", &root.display().to_string()]);
    let source = root.join("sources").join("probe");
    make_payload(&source, "Probe.asi");
    write_mod_config(&root, "probe", &source, "plugins", "asi");
    let config = root
        .join(".sa-mod-manager")
        .join("mods")
        .join("probe")
        .join("mod.json");
    write_profile(&root, "smoke", "probe", &config);

    run(
        &root,
        &["prepare-run", "smoke", "--game", &root.display().to_string()],
    );
    assert!(root.join("plugins").join("Probe.asi").is_file());
    let journal = latest_journal(&root);
    run(
        &root,
        &[
            "cleanup-run",
            &journal.display().to_string(),
            "--game",
            &root.display().to_string(),
        ],
    );
    assert!(!root.join("plugins").join("Probe.asi").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// (ScriptHookDotNet), not get classified as ModLoader content.
#[test]
fn gta_iv_scripts_archive_installs_into_scripts_folder()
{
    let root = temp_root("gtaiv-scripts");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("script-mod.zip");
    write_zip(
        &package,
        &[
            ("scripts/MyScript.net.dll", b"dll"),
            ("scripts/MyScript.ini", b"cfg"),
        ],
    );

    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let mods_root = root.join(".sa-mod-manager").join("mods");
    let config = fs::read_dir(&mods_root)
        .expect("read mods")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("mod.json"))
        .find(|path| path.is_file())
        .expect("imported mod config");
    run(
        &root,
        &[
            "profile-add",
            "default",
            &config.display().to_string(),
            "--game",
            &game,
        ],
    );

    run(&root, &["prepare-run", "default", "--game", &game]);
    let scripts = root.join("scripts");
    assert!(
        scripts.join("MyScript.net.dll").is_file(),
        "the .net.dll script was not routed to scripts/"
    );
    assert!(scripts.join("MyScript.ini").is_file());
    // It must not appear where ModLoader content used to be routed.
    assert!(!root.join("plugins").join("MyScript.net.dll").exists());

    let journal = latest_journal(&root);
    run(
        &root,
        &[
            "cleanup-run",
            &journal.display().to_string(),
            "--game",
            &game,
        ],
    );
    assert!(!scripts.join("MyScript.net.dll").exists());
    assert!(!scripts.join("MyScript.ini").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A package carrying `update/common/...` must keep the whole overlay prefix;
/// flattening it into `update/` would break the CE overlay layout.
#[test]
fn gta_iv_update_overlay_keeps_its_subtree()
{
    let root = temp_root("gtaiv-overlay");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("overlay.zip");
    write_zip(&package, &[("update/common/data/handling.dat", b"data")]);

    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let mods_root = root.join(".sa-mod-manager").join("mods");
    let config = fs::read_dir(&mods_root)
        .expect("read mods")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("mod.json"))
        .find(|path| path.is_file())
        .expect("imported mod config");
    let document: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&config).expect("read config"))
            .expect("parse config");
    let mod_id = document.get("id").and_then(Value::as_str).expect("mod id").to_string();
    // Overlay packages can classify as a reviewed shape; approve for the run.
    run(&root, &["review", &mod_id, "approved", "--game", &game]);
    run(
        &root,
        &[
            "profile-add",
            "default",
            &config.display().to_string(),
            "--game",
            &game,
        ],
    );

    run(&root, &["prepare-run", "default", "--game", &game]);
    assert!(
        root.join("update")
            .join("common")
            .join("data")
            .join("handling.dat")
            .is_file(),
        "overlay subtree was flattened"
    );
    assert!(!root.join("update").join("data").join("handling.dat").exists());

    let journal = latest_journal(&root);
    run(
        &root,
        &[
            "cleanup-run",
            &journal.display().to_string(),
            "--game",
            &game,
        ],
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Adopting a GTA IV install must reference the live folders, never invent a
/// modloader/ path.
#[test]
fn gta_iv_adopt_cli_creates_identity_roots()
{
    let root = temp_root("gtaiv-adopt");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    fs::create_dir_all(root.join("plugins")).expect("create plugins");
    fs::write(root.join("plugins").join("Mod.asi"), b"asi").expect("write plugin");

    run(
        &root,
        &[
            "adopt",
            "--apply",
            "--profile",
            "adopted-iv",
            "--game",
            &game,
        ],
    );

    let profile_path = root
        .join(".sa-mod-manager")
        .join("profiles")
        .join("adopted-iv.json");
    let profile: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&profile_path).expect("read profile"))
            .expect("parse profile");
    let mut targets: Vec<String> = Vec::new();
    for entry in profile.get("mods").and_then(Value::as_array).expect("profile mods")
    {
        let config_path = entry.get("config").and_then(Value::as_str).expect("config path");
        let config: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(config_path).expect("read mod config"))
                .expect("parse mod config");
        for root in config.get("install_roots").and_then(Value::as_array).expect("install roots")
        {
            assert_ne!(root.get("kind").and_then(Value::as_str), Some("modloader"));
            targets.push(root.get("target").and_then(Value::as_str).unwrap_or_default().to_string());
        }
    }
    assert!(targets.iter().any(|target| target == "plugins"));
    assert!(!targets.iter().any(|target| target.starts_with("modloader/")));
    fs::remove_dir_all(&root).expect("remove fixture");
}
