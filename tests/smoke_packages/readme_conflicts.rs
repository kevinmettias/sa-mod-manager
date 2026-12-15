//! Readme-declared incompatibilities: a named conflict warns at preflight, generic advice is not stored as one.

use std::fs;
use super::*;

#[test]
fn preflight_warns_when_a_readme_conflict_names_an_enabled_mod()
{
    let root = temp_root("readme-conflict");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let state = root.join(".sa-mod-manager");
    let alpha_config = state.join("mods").join("alpha").join("mod.json");
    let beta_config = state.join("mods").join("beta").join("mod.json");
    fs::create_dir_all(alpha_config.parent().expect("config dir")).expect("create mods");
    fs::create_dir_all(beta_config.parent().expect("config dir")).expect("create mods");
    fs::write(
        &alpha_config,
        serde_json::json!({
            "version": 1,
            "id": "alpha",
            "name": "Alpha Visuals",
            "package": "x",
            "enabled": true,
            "install_roots": [],
            "readme_conflicts": [{
                "text": "These mods are NOT compatible with Alpha: -Beta Blocker Mod",
                "evidence": "Incompatible Mods.txt line 2",
            }],
        })
        .to_string(),
    )
    .expect("write alpha");
    fs::write(
        &beta_config,
        serde_json::json!({
            "version": 1,
            "id": "beta",
            "name": "Beta Blocker Mod",
            "package": "y",
            "enabled": true,
            "install_roots": [],
        })
        .to_string(),
    )
    .expect("write beta");
    let profile = serde_json::json!({
        "version": 1,
        "name": "rc",
        "mods": [
            {"id": "alpha", "enabled": true, "load_order": 0, "config": alpha_config.display().to_string()},
            {"id": "beta", "enabled": true, "load_order": 1, "config": beta_config.display().to_string()},
        ]
    });
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    fs::write(
        profiles.join("rc.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");

    let output = run(&root, &["preflight", "rc", "--game", &game, "--json", "--force"]);
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse preflight");
    let warnings: Vec<&str> = report
        .pointer("/warnings")
        .and_then(serde_json::Value::as_array)
        .expect("warnings")
        .iter()
        .filter_map(|warning| warning.as_str())
        .collect();
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("readme lists") && warning.contains("beta")),
        "{warnings:?}"
    );

    // The same declarations are inspectable on the mod itself.
    let info = run(&root, &["mod", "info", "alpha", "--json", "--game", &game]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    assert_eq!(
        info.pointer("/readme_conflicts/0/text"),
        Some(&serde_json::json!("These mods are NOT compatible with Alpha: -Beta Blocker Mod"))
    );
    assert!(info
        .pointer("/readme_conflicts/0/evidence")
        .and_then(serde_json::Value::as_str)
        .expect("evidence")
        .contains("Incompatible Mods.txt"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn conditional_readme_advice_is_not_stored_as_a_named_conflict()
{
    // The real Proper Fixes readme says "If any mod causes conflict with this
    // one…" and "If you find any bugs…". Those are generic advice, not named
    // incompatibilities; storing them let preflight accuse an unrelated mod
    // whose id shares a word ("original" from "original .ipl files").
    let root = temp_root("readme-advice");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("advice.zip");
    write_zip(
        &package,
        &[
            (
                "Readme (or die).txt",
                b"Proper Fixes\nIf any mod causes conflict with this one, ask the mod author to adapt it. It usually causes conflicts with other mods that replace the game's original .ipl and .ide files.\nIf you find any bugs, make sure it's caused by this mod and not conflict with another one, and let us know.\n",
            ),
            ("Proper Fixes/Additional Models/Loader.txt", b"IDE DATA/MAPS/ProperFixes.ide\n"),
            ("Proper Fixes/models/properfixes.txd", b"txd"),
        ],
    );
    run(&root, &["import", &package.display().to_string(), "--game", &game]);

    let info = run(&root, &["mod", "info", "advice", "--game", &game, "--json"]);
    let info: serde_json::Value = serde_json::from_slice(&info.stdout).expect("parse mod info");
    let conflicts = info
        .pointer("/readme_conflicts")
        .and_then(serde_json::Value::as_array)
        .expect("readme conflicts");
    assert!(
        conflicts
            .iter()
            .all(|conflict| !conflict["text"].as_str().unwrap_or_default().starts_with("If ")),
        "generic conditional advice is not stored as a named conflict: {conflicts:?}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
