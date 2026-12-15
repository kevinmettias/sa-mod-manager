//! Comparing and adopting the files a foreign mod manager has installed.

use std::fs;
use super::*;

#[test]
fn foreign_diff_compares_installed_files_with_a_plan()
{
    let root = temp_root("foreign-diff");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("alpha_src");
    fs::create_dir_all(source.join("data")).expect("create fixture");
    fs::write(source.join("data").join("a.dat"), b"a").expect("write fixture");
    fs::write(source.join("data").join("b.dat"), b"b").expect("write fixture");
    let state = root.join(".sa-mod-manager");
    let dir = state.join("mods").join("alpha");
    fs::create_dir_all(&dir).expect("create fixture");
    let config_path = dir.join("mod.json");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"alpha","package":"x","source_root":"{}","install_roots":[{{"source":".","target":".","kind":"direct","enabled":true}}]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(
        profiles.join("p.json"),
        format!(
            r#"{{"version":1,"name":"p","mods":[{{"id":"alpha","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
            config_path.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    let installed = root.join("installed.ini");
    fs::write(
        &installed,
        r#"[Some Mod]
ModName=Some Mod
installtype=invalidate
file=data\a.dat
file=data\c.dat
"#,
    )
    .expect("write fixture");

    let root_text = root.to_str().expect("path");
    let output = run(
        &root,
        &[
            "foreign",
            "diff",
            installed.to_str().expect("path"),
            "--profile",
            "p",
            "--game",
            root_text,
        ],
    );
    let output = String::from_utf8_lossy(&output.stdout);
    assert!(output.contains("installed files: 2; plan targets: 2"), "{output}");
    assert!(output.contains("only installed: data/c.dat"), "{output}");
    assert!(output.contains("only plan: data/b.dat"), "{output}");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn foreign_apply_enables_the_mods_a_foreign_manager_has_installed()
{
    let root = temp_root("foreign-apply");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let low_source = root.join("sources").join("low");
    let high_source = root.join("sources").join("high");
    make_payload(&low_source, "low.asi");
    make_payload(&high_source, "high.asi");
    write_mod_config(&root, "low_mod", &low_source, "modloader/Low", "modloader");
    write_mod_config(&root, "high_mod", &high_source, "modloader/High", "modloader");
    let state = root.join(".sa-mod-manager");
    let low_config = state.join("mods").join("low_mod").join("mod.json");
    let high_config = state.join("mods").join("high_mod").join("mod.json");
    let profile = serde_json::json!({
        "version": 1,
        "name": "foreign",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "low_mod", "enabled": false, "load_order": 100, "config": low_config.display().to_string()},
            {"id": "high_mod", "enabled": true, "load_order": 200, "config": high_config.display().to_string()},
        ]
    });
    fs::create_dir_all(state.join("profiles")).expect("create profiles");
    fs::write(
        state.join("profiles").join("foreign.json"),
        serde_json::to_string_pretty(&profile).expect("serialize profile"),
    )
    .expect("write profile");
    let installed = root.join("installed.ini");
    fs::write(
        &installed,
        "[low]\nModName=low_mod\ninstalltype=replace\nfile=modloader/Low/low.asi\n\
         [unknown]\nModName=Unknown Package\nfile=x.file\n",
    )
    .expect("write installed.ini");
    let game = root.to_str().expect("fixture path");

    let preview = run(
        &root,
        &[
            "foreign",
            "apply",
            installed.to_str().expect("installed path"),
            "--profile",
            "foreign",
            "--game",
            game,
            "--json",
        ],
    );
    let preview: serde_json::Value =
        serde_json::from_slice(&preview.stdout).expect("parse preview report");
    assert_eq!(preview.get("activated"), Some(&serde_json::json!(1)));
    assert_eq!(preview.get("applied"), Some(&serde_json::json!(false)));
    let unmatched: Vec<&str> = preview
        .get("unmatched")
        .and_then(serde_json::Value::as_array)
        .expect("unmatched")
        .iter()
        .filter_map(|name| name.as_str())
        .collect();
    assert!(unmatched.iter().any(|name| name.contains("Unknown Package")));

    run(
        &root,
        &[
            "foreign",
            "apply",
            installed.to_str().expect("installed path"),
            "--profile",
            "foreign",
            "--game",
            game,
            "--apply",
        ],
    );
    let profile: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(state.join("profiles").join("foreign.json")).expect("read profile"),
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
    assert_eq!(low_enabled, Some(true), "the foreign install enables the mod");
    fs::remove_dir_all(&root).expect("remove fixture");
}
