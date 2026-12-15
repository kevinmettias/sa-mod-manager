//! Ordering rules: readme order instructions, stored profile rules and conflict preferences surviving a solve.

use std::fs;
use super::*;

#[test]
fn readme_order_instructions_are_recorded_at_import()
{
    let root = temp_root("readme-order");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let package = root.join("ordered.zip");
    write_zip(
        &package,
        &[
            ("OrderedFix.asi", b"asi".as_slice()),
            (
                "Readme.txt",
                b"Load after Proper Fixes.\nLoad before Overlay Base.\n".as_slice(),
            ),
        ],
    );
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    run(
        &root,
        &[
            "import",
            package.to_str().expect("package path"),
            "--game",
            &game,
        ],
    );
    let mods = root.join(".sa-mod-manager").join("mods");
    let config_text = fs::read_dir(&mods)
        .expect("mods dir")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("mod.json"))
        .find(|path| path.is_file())
        .and_then(|path| fs::read_to_string(path).ok())
        .expect("imported config");
    assert!(
        config_text.contains("readme_order"),
        "readme ordering is recorded: {config_text}"
    );
    assert!(config_text.contains("Proper Fixes"));
    assert!(config_text.contains("\"kind\":\"after\""), "{config_text}");
    assert!(config_text.contains("\"kind\":\"before\""), "{config_text}");
    assert!(config_text.contains("Overlay Base"), "{config_text}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn readme_order_edges_apply_in_both_directions()
{
    let root = temp_root("readme-before");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let state = root.join(".sa-mod-manager");
    let mod_a = state.join("mods").join("a").join("mod.json");
    let mod_b = state.join("mods").join("b").join("mod.json");
    fs::create_dir_all(mod_a.parent().expect("mod dir")).expect("create mods");
    fs::create_dir_all(mod_b.parent().expect("mod dir")).expect("create mods");
    fs::write(
        &mod_a,
        r#"{"version":1,"id":"a","package":"x","enabled":true,"install_roots":[]}"#,
    )
    .expect("write mod a");
    for (profile, kind) in readme_order_edges_apply_in_both_directions_cases()
    {
        fs::write(
            &mod_b,
            format!(
                r#"{{"version":1,"id":"b","package":"x","enabled":true,"install_roots":[],"readme_order":[{{"kind":"{kind}","target":"a","evidence":"Readme.txt line 3: load {kind} a"}}]}}"#
            ),
        )
        .expect("write mod b");
        let document = serde_json::json!({
            "version": 1,
            "name": profile,
            "mods": [
                {"id": "a", "enabled": true, "load_order": 0, "config": mod_a.display().to_string()},
                {"id": "b", "enabled": true, "load_order": 1, "config": mod_b.display().to_string()},
            ]
        });
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).expect("create profiles");
        fs::write(
            profiles.join(format!("{profile}.json")),
            serde_json::to_string_pretty(&document).expect("serialize profile"),
        )
        .expect("write profile");

        let output = run(&root, &["load-order", profile, "--game", &game, "--json"]);
        let report: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("parse load order");
        let ids: Vec<&str> = report
            .get("order")
            .and_then(serde_json::Value::as_array)
            .expect("order list")
            .iter()
            .map(|entry| entry["id"].as_str().expect("order id"))
            .collect();
        let expected: Vec<&str> = if kind == "before" {
            vec!["b", "a"]
        } else {
            vec!["a", "b"]
        };
        assert_eq!(ids, expected, "readme `{kind}` direction: {}", output.stdout.escape_ascii());
        let edge = report
            .get("constraints")
            .and_then(serde_json::Value::as_array)
            .expect("constraints")
            .iter()
            .find(|constraint| constraint["source"] == "readme")
            .expect("readme edge");
        assert_eq!(edge["status"], "applied");
    }
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// Cases for `readme_order_edges_apply_in_both_directions`, declared apart from the logic that reads them.
fn readme_order_edges_apply_in_both_directions_cases() -> Vec<(&'static str, &'static str)>
{
    return vec![("before", "before"), ("after", "after")];
}

#[test]
fn a_profile_rule_is_stored_and_survives_a_later_solve()
{
    let root = temp_root("profile-rule");
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = root.join("mod-config.json");
    let profile_path = profiles.join("rules.json");
    let mut document = serde_json::json!({
        "version": 1,
        "name": "rules",
        "game_root": root.display().to_string(),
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
    let game = root.to_str().expect("fixture path");
    let solve = |root: &std::path::Path, extra: &[&str]| -> Vec<String> {
        let mut arguments = vec!["load-order", "rules", "--game", game, "--apply", "--json"];
        arguments.extend_from_slice(extra);
        let output = run(root, &arguments);
        let report: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("parse load order");
        return report
            .get("order")
            .and_then(serde_json::Value::as_array)
            .expect("order")
            .iter()
            .map(|entry| entry["id"].as_str().expect("id").to_string())
            .collect();
    };
    assert_eq!(
        solve(&root, &["--rule", "high", "low"]),
        vec!["middle", "high", "low"]
    );

    // Rewrite the numeric order; the stored rule must still win on the next solve.
    document = serde_json::from_str(
        &fs::read_to_string(&profile_path).expect("read updated profile"),
    )
    .expect("parse updated profile");
    for entry in document.get_mut("mods").and_then(serde_json::Value::as_array_mut).expect("mods")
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
    assert_eq!(
        solve(&root, &[]),
        vec!["middle", "high", "low"],
        "the stored rule survives a later solve"
    );

    document = serde_json::from_str(
        &fs::read_to_string(&profile_path).expect("read updated profile"),
    )
    .expect("parse updated profile");
    for entry in document.get_mut("mods").and_then(serde_json::Value::as_array_mut).expect("mods")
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
    assert_eq!(
        solve(&root, &["--clear-rules"]),
        vec!["low", "middle", "high"],
        "clearing the rule returns to the numeric order"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_conflict_preference_survives_a_later_solve()
{
    let root = temp_root("conflict-rule");
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = root.join("mod-config.json");
    let profile_path = profiles.join("pair.json");
    fs::write(
        &profile_path,
        serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "name": "pair",
            "mods": [
                {"id": "b", "enabled": true, "load_order": 0, "config": config.display().to_string()},
                {"id": "a", "enabled": true, "load_order": 1, "config": config.display().to_string()},
            ]
        }))
        .expect("serialize profile"),
    )
    .expect("write profile");
    let game = root.to_str().expect("fixture path");
    run(&root, &["conflict-prefer", "pair", "a", "b", "--game", game]);

    // Reverse the numeric order, keeping the stored rule; the next solve must
    // still put the preferred winner first.
    let mut document: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&profile_path).expect("read profile"),
    )
    .expect("parse profile");
    for entry in document.get_mut("mods").and_then(serde_json::Value::as_array_mut).expect("mods")
    {
        let id = entry["id"].as_str().expect("id");
        entry["load_order"] = serde_json::json!(if id == "b" { 0 } else { 1 });
    }
    fs::write(
        &profile_path,
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("rewrite profile");

    let output = run(
        &root,
        &["load-order", "pair", "--game", game, "--apply", "--json"],
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse order");
    let ids: Vec<&str> = report
        .get("order")
        .and_then(serde_json::Value::as_array)
        .expect("order")
        .iter()
        .map(|entry| entry["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["a", "b"]);
    fs::remove_dir_all(&root).expect("remove fixture");
}
