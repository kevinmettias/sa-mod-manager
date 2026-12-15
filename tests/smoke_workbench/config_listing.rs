//! The `configs` command listing key-value config files with their setting counts and providers.

use std::fs;
use super::*;

#[test]
fn configs_lists_key_value_configs_with_setting_counts()
{
    let root = temp_root("configs");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let state = root.join(".sa-mod-manager");
    let mut configs = Vec::new();
    for (id, files) in [
        ("alpha", [("settings.ini", "[A]\nK=1\n"), ("readme.txt", "docs"), ("desktop.ini", "[.ShellClassInfo]\nIconResource=shell32.dll\n")]),
        ("beta", [("settings.ini", "[A]\nK=2\n"), ("extra.cfg", "[B]\nX=1\nY=2\n"), ("notes.txt", "docs")]),
    ]
    {
        let source = root.join("sources").join(id);
        fs::create_dir_all(&source).expect("create source");
        for (name, text) in files
        {
            fs::write(source.join(name), text).expect("write file");
        }
        let dir = state.join("mods").join(id);
        fs::create_dir_all(&dir).expect("create mod dir");
        let config_path = dir.join("mod.json");
        let document = serde_json::json!({
            "version": 1,
            "id": id,
            "package": source.display().to_string(),
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [{
                "source": ".",
                "target": ".",
                "kind": "direct",
                "enabled": true,
                "optional": false
            }]
        });
        fs::write(
            &config_path,
            serde_json::to_string_pretty(&document).expect("serialize config"),
        )
        .expect("write config");
        configs.push(config_path);
    }
    // A config saved in a legacy Windows code page (ENB/ReShade presets are
    // commonly cp1252) still has settings to remix; a UTF-8-only read used to
    // drop it from this list silently.
    let legacy = root.join("sources").join("alpha").join("legacy.ini");
    let mut legacy_bytes = b"[S]\r\nKey=pre".to_vec();
    legacy_bytes.push(0xE7);
    legacy_bytes.extend_from_slice(b"\r\nOther=1\r\n");
    fs::write(&legacy, &legacy_bytes).expect("write legacy fixture");
    let [alpha_config, beta_config] = configs.as_slice() else
    {
        panic!("expected the alpha and beta configs, got {configs:?}");
    };
    let profile = serde_json::json!({
        "version": 1,
        "name": "configs",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "alpha", "enabled": true, "load_order": 100, "config": alpha_config.display().to_string()},
            {"id": "beta", "enabled": true, "load_order": 200, "config": beta_config.display().to_string()},
        ]
    });
    fs::write(
        state.join("profiles").join("configs.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");

    let listed = run(&root, &["configs", "configs", "--game", &game, "--json"]);
    let listed: serde_json::Value =
        serde_json::from_slice(&listed.stdout).expect("parse configs");
    let entries = listed.as_array().expect("configs list");
    assert_eq!(entries.len(), 3);
    assert!(
        entries.iter().all(|entry| entry["target"] != "desktop.ini"),
        "folder metadata is not a config: {entries:?}"
    );
    let settings = entries
        .iter()
        .find(|entry| entry["target"] == "settings.ini")
        .expect("settings.ini listed");
    assert_eq!(settings["settings"], 1);
    let providers: Vec<&str> = settings["providers"]
        .as_array()
        .expect("providers")
        .iter()
        .filter_map(|provider| provider.as_str())
        .collect();
    assert_eq!(providers, vec!["alpha", "beta"]);
    let extra = entries
        .iter()
        .find(|entry| entry["target"] == "extra.cfg")
        .expect("extra.cfg listed");
    assert_eq!(extra["settings"], 2);
    let legacy = entries
        .iter()
        .find(|entry| entry["target"] == "legacy.ini")
        .expect("a cp1252 config is still listed");
    assert_eq!(legacy["settings"], 2);

    let alpha_only = run(
        &root,
        &[
            "configs", "configs", "--game", &game, "--from", "alpha", "--json",
        ],
    );
    let alpha_only: serde_json::Value =
        serde_json::from_slice(&alpha_only.stdout).expect("parse alpha configs");
    assert_eq!(alpha_only.as_array().expect("alpha list").len(), 2);
    fs::remove_dir_all(&root).expect("remove fixture");
}
