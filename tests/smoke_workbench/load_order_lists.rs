//! Load-order export and import through MO2 and Bethesda tool lists, with activation markers and separators.

use std::fs;
use super::*;

#[test]
fn order_export_writes_tool_lists_and_round_trips_through_mo2()
{
    let root = temp_root("order-export");
    write_two_mod_profile(&root, "export", "low_mod", "high_mod");
    let game = root.to_str().expect("fixture path");
    let mo2_path = root.join("modlist.txt");
    let output = run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--export-list",
            mo2_path.to_str().expect("modlist path"),
            "--mo2",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse export report");
    assert_eq!(report.get("format"), Some(&serde_json::json!("mo2")));
    assert_eq!(report.get("enabled"), Some(&serde_json::json!(2)));
    let exported = fs::read_to_string(&mo2_path).expect("read modlist");
    assert_eq!(exported, "+high_mod\r\n+low_mod");

    // A scrambled MO2 list imports with its top entry as highest priority.
    let scrambled = root.join("scrambled.txt");
    fs::write(&scrambled, "+low_mod\n+high_mod\n").expect("write scrambled list");
    run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--import-list",
            scrambled.to_str().expect("scrambled path"),
            "--mo2",
        ],
    );
    run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--export-list",
            mo2_path.to_str().expect("modlist path"),
            "--mo2",
        ],
    );
    let text = fs::read_to_string(&mo2_path).expect("read modlist");
    assert_eq!(text, "+low_mod\r\n+high_mod");

    // Re-importing the original export restores the original order.
    let original = root.join("original.txt");
    fs::write(&original, exported.as_bytes()).expect("write original list");
    run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--import-list",
            original.to_str().expect("original path"),
            "--mo2",
        ],
    );
    run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--export-list",
            mo2_path.to_str().expect("modlist path"),
            "--mo2",
        ],
    );
    let text = fs::read_to_string(&mo2_path).expect("read modlist");
    assert_eq!(text, "+high_mod\r\n+low_mod");

    // Bethesda-style export lists enabled mods in ascending load order.
    let plugins_path = root.join("plugins.txt");
    run(
        &root,
        &[
            "load-order",
            "export",
            "--game",
            game,
            "--export-list",
            plugins_path.to_str().expect("plugins path"),
        ],
    );
    let text = fs::read_to_string(&plugins_path).expect("read plugin list");
    assert_eq!(text, "*low_mod\r\n*high_mod");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn mo2_import_applies_activation_markers()
{
    let root = temp_root("order-activation");
    write_two_mod_profile(&root, "act", "low_mod", "high_mod");
    let list = root.join("modlist.txt");
    fs::write(&list, "-low_mod
+high_mod
").expect("write list");
    let game = root.to_str().expect("fixture path");
    let output = run(
        &root,
        &[
            "load-order",
            "act",
            "--game",
            game,
            "--import-list",
            list.to_str().expect("list path"),
            "--mo2",
            "--apply-activation",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse import report");
    assert_eq!(report.get("activated"), Some(&serde_json::json!(0)));
    assert_eq!(report.get("deactivated"), Some(&serde_json::json!(1)));
    let profile: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(
            root.join(".sa-mod-manager")
                .join("profiles")
                .join("act.json"),
        )
        .expect("read profile"),
    )
    .expect("parse profile");
    let mut low_enabled = None;
    for entry in profile.get("mods").and_then(serde_json::Value::as_array).expect("mods")
    {
        if entry["id"] == "low_mod"
        {
            low_enabled = entry["enabled"].as_bool();
        }
    }
    assert_eq!(low_enabled, Some(false), "the - marker disables the mod");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn bethesda_import_deactivates_unstarred_plugins_and_export_keeps_them()
{
    let root = temp_root("bethesda-activation");
    write_two_mod_profile(&root, "plugins", "off_mod", "on_mod");
    let list = root.join("plugins.txt");
    fs::write(&list, "*on_mod\noff_mod\n").expect("write list");
    let game = root.to_str().expect("fixture path");
    let output = run(
        &root,
        &[
            "load-order",
            "plugins",
            "--game",
            game,
            "--import-list",
            list.to_str().expect("list path"),
            "--bethesda",
            "--apply-activation",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse import report");
    assert_eq!(report.get("activated"), Some(&serde_json::json!(0)));
    assert_eq!(report.get("deactivated"), Some(&serde_json::json!(1)));

    let export = root.join("exported-plugins.txt");
    run(
        &root,
        &[
            "load-order",
            "plugins",
            "--game",
            game,
            "--export-list",
            export.to_str().expect("export path"),
        ],
    );
    let text = fs::read_to_string(&export).expect("read exported list");
    assert!(text.contains("*on_mod"), "{text}");
    assert!(
        text.lines().any(|line| line == "off_mod"),
        "a disabled plugin exports unprefixed: {text}"
    );
    assert!(!text.contains("*off_mod"), "{text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn mo2_separators_and_disabled_slots_round_trip()
{
    let root = temp_root("mo2-separators");
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = root.join("mod-config.json");
    let document = serde_json::json!({
        "version": 1,
        "name": "sep",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "low", "enabled": true, "load_order": 0, "config": config.display().to_string()},
            {"id": "middle", "enabled": true, "load_order": 1, "config": config.display().to_string()},
            {"id": "high", "enabled": true, "load_order": 2, "config": config.display().to_string()},
        ]
    });
    fs::write(
        profiles.join("sep.json"),
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");
    let list = root.join("modlist.txt");
    fs::write(&list, "+high\n-middle\n+Graphics_separator\n+low\n").expect("write list");
    let game = root.to_str().expect("fixture path");
    run(
        &root,
        &[
            "load-order",
            "sep",
            "--game",
            game,
            "--import-list",
            list.to_str().expect("list path"),
            "--mo2",
            "--apply-activation",
            "--json",
        ],
    );
    let export = root.join("exported.txt");
    run(
        &root,
        &[
            "load-order",
            "sep",
            "--game",
            game,
            "--export-list",
            export.to_str().expect("export path"),
            "--mo2",
        ],
    );
    assert_eq!(
        fs::read_to_string(&export).expect("read exported list"),
        "+high\r\n-middle\r\n+Graphics_separator\r\n+low",
        "the disabled slot and its separator survive the round trip"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
