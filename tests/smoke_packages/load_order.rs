//! LOOT order imports and catalog ordering rules: applied, merged, scoped to a game and kept across later solves.

use std::fs;
use super::*;

#[test]
fn loot_order_import_applies_rules_and_reports_a_missing_target()
{
    let root = temp_root("loot-import");
    write_two_mod_profile(&root, "loot", "extension_mod", "base_mod");
    let userlist = root.join("userlist.yaml");
    fs::write(
        &userlist,
        "plugins:\n  - name: 'extension_mod'\n    after: ['base_mod']\n    req: ['absent_mod']\ngroups:\n  - name: 'ui'\n    after: ['base']\n",
    )
    .expect("write userlist");
    let output = run(
        &root,
        &[
            "load-order",
            "loot",
            "--game",
            root.to_str().expect("fixture path"),
            "--import-loot",
            userlist.to_str().expect("userlist path"),
            "--apply",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse LOOT import report");
    assert_eq!(report.pointer("/applied"), Some(&serde_json::json!(true)));
    assert_eq!(report.pointer("/order/0/id"), Some(&serde_json::json!("base_mod")));
    assert_eq!(report.pointer("/order/1/id"), Some(&serde_json::json!("extension_mod")));
    let statuses: Vec<&str> = report
        .pointer("/constraints")
        .and_then(serde_json::Value::as_array)
        .expect("constraints list")
        .iter()
        .map(|constraint| constraint["status"].as_str().expect("status"))
        .collect();
    assert!(statuses.contains(&"applied"));
    assert!(statuses.contains(&"missing-requirement"));
    assert!(
        report
            .pointer("/unmatched_groups")
            .and_then(serde_json::Value::as_array)
            .expect("unmatched groups")
            .iter()
            .any(|group| group == "ui"),
        "a group defined only in a masterlist is named: {:?}",
        report.pointer("/unmatched_groups")
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A masterlist and a userlist passed together are merged like LOOT merges
/// them, so both files' ordering rules apply in one solve.
#[test]
fn repeated_loot_imports_merge_into_one_order()
{
    let root = temp_root("loot-merge");
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = root.join("mod-config.json");
    let document = serde_json::json!({
        "version": 1,
        "name": "merged",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "low", "enabled": true, "load_order": 0, "config": config.display().to_string()},
            {"id": "middle", "enabled": true, "load_order": 1, "config": config.display().to_string()},
            {"id": "high", "enabled": true, "load_order": 2, "config": config.display().to_string()},
        ]
    });
    fs::write(
        profiles.join("merged.json"),
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");
    let master = root.join("masterlist.yaml");
    fs::write(
        &master,
        "plugins:\n  - name: 'high'\n    after: ['middle']\n",
    )
    .expect("write masterlist");
    let user = root.join("userlist.yaml");
    fs::write(&user, "plugins:\n  - name: 'low'\n    after: ['high']\n").expect("write userlist");
    let game = root.to_str().expect("fixture path");
    let output = run(
        &root,
        &[
            "load-order",
            "merged",
            "--game",
            game,
            "--import-loot",
            master.to_str().expect("masterlist path"),
            "--import-loot",
            user.to_str().expect("userlist path"),
            "--apply",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse LOOT import report");
    let ids: Vec<&str> = report
        .pointer("/order")
        .and_then(serde_json::Value::as_array)
        .expect("order")
        .iter()
        .map(|entry| entry["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["middle", "high", "low"]);
    assert_eq!(report.pointer("/rules"), Some(&serde_json::json!(2)));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// A user compatibility catalog can now scope a `priority_above` rule to a
/// non-SA adapter; the bundled SA rule stays SA-only.
#[test]
fn a_user_catalog_can_order_mods_for_another_game()
{
    let root = temp_root("catalog-adapter");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = root.join("mod-config.json");
    fs::write(
        profiles.join("iv.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "name": "iv",
            "mods": [
                {"id": "a", "enabled": true, "load_order": 0, "config": config.display().to_string()},
                {"id": "b", "enabled": true, "load_order": 1, "config": config.display().to_string()},
            ]
        }))
        .expect("serialize profile"),
    )
    .expect("write profile");
    let catalog = root.join("catalog.json");
    fs::write(
        &catalog,
        r#"{"rules":[{"id":"iv-order","kind":"priority_above","adapter":"gta-iv","above":"a","below":"b","severity":"error","message":"a loads after b"}]}"#,
    )
    .expect("write catalog");
    let manager_config = root.join("manager-config.json");
    fs::write(
        &manager_config,
        format!(
            r#"{{"compatibility_rules":"{}"}}"#,
            catalog.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write manager config");
    let game = root.to_str().expect("fixture path");
    let output = run(
        &root,
        &[
            "load-order",
            "iv",
            "--game",
            game,
            "--config",
            manager_config.to_str().expect("config path"),
            "--json",
        ],
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse order");
    let ids: Vec<&str> = report
        .pointer("/order")
        .and_then(serde_json::Value::as_array)
        .expect("order")
        .iter()
        .map(|entry| entry["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["b", "a"]);
    assert!(report
        .pointer("/constraints")
        .and_then(serde_json::Value::as_array)
        .expect("constraints")
        .iter()
        .any(|constraint| constraint["source"] == "catalog"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Applying a LOOT import stores its edges on the profile, so a later solve
/// that knows nothing about the LOOT file still keeps the imported order.
#[test]
fn an_applied_loot_order_survives_a_later_solve()
{
    let root = temp_root("loot-persist");
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = root.join("mod-config.json");
    let profile_path = profiles.join("kept.json");
    let mut document = serde_json::json!({
        "version": 1,
        "name": "kept",
        "mods": [
            {"id": "low", "enabled": true, "load_order": 0, "config": config.display().to_string()},
            {"id": "middle", "enabled": true, "load_order": 1, "config": config.display().to_string()},
            {"id": "high", "enabled": true, "load_order": 2, "config": config.display().to_string()},
        ]
    });
    fs::write(
        &profile_path,
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");
    let user = root.join("userlist.yaml");
    fs::write(&user, "plugins:\n  - name: 'low'\n    after: ['high']\n").expect("write userlist");
    let game = root.to_str().expect("fixture path");
    let output = run(
        &root,
        &[
            "load-order",
            "kept",
            "--game",
            game,
            "--import-loot",
            user.to_str().expect("userlist path"),
            "--apply",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse LOOT import report");
    assert!(report.pointer("/persisted_rules").and_then(serde_json::Value::as_u64).unwrap_or(0) >= 1);

    document = serde_json::from_str(
        &fs::read_to_string(&profile_path).expect("read updated profile"),
    )
    .expect("parse updated profile");
    for entry in document.pointer_mut("/mods").and_then(serde_json::Value::as_array_mut).expect("mods")
    {
        let id = entry["id"].as_str().expect("id");
        entry["load_order"] = serde_json::json!(match id
        {
            "low" => 0,
            "middle" => 1,
            _ => 2,
        });
    }
    fs::write(
        &profile_path,
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("rewrite profile");
    let output = run(
        &root,
        &["load-order", "kept", "--game", game, "--apply", "--json"],
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse order");
    let ids: Vec<&str> = report
        .pointer("/order")
        .and_then(serde_json::Value::as_array)
        .expect("order")
        .iter()
        .map(|entry| entry["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["middle", "high", "low"]);
    fs::remove_dir_all(&root).expect("remove fixture");
}
