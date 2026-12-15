//! GTA V deploys: adopting a live install and routing scripts packages into scripts/.

use std::fs;
use serde_json::Value;
use super::*;

/// Adopting a GTA V install references the live mods/, scripts/ and lml/
/// folders as identity roots.
#[test]
fn gta_v_adopt_cli_creates_identity_roots()
{
    let root = temp_root("gta-v-adopt");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    fs::create_dir_all(root.join("mods").join("OpenIVMod")).expect("create mods");
    fs::write(root.join("mods").join("OpenIVMod").join("readme.txt"), b"x").expect("write mod");
    fs::create_dir_all(root.join("scripts")).expect("create scripts");
    fs::write(root.join("scripts").join("MyScript.net.dll"), b"dll").expect("write script");

    run(
        &root,
        &[
            "adopt",
            "--apply",
            "--profile",
            "adopted-v",
            "--game",
            &game,
        ],
    );

    let profile_path = root
        .join(".sa-mod-manager")
        .join("profiles")
        .join("adopted-v.json");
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
    assert!(targets.iter().any(|target| target == "mods"));
    assert!(targets.iter().any(|target| target == "scripts"));
    assert!(!targets.iter().any(|target| target.starts_with("modloader/")));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A GTA V package carrying scripts/ content must land in scripts/.
#[test]
fn gta_v_scripts_archive_installs_into_scripts_folder()
{
    let root = temp_root("gta-v-scripts");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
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
    assert!(scripts.join("MyScript.net.dll").is_file());
    assert!(scripts.join("MyScript.ini").is_file());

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
    fs::remove_dir_all(&root).expect("remove fixture");
}
