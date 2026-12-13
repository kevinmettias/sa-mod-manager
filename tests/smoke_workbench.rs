//! Workbench smoke tests: load order, config files, declared dependencies, profile
//! patches, refusals, readme order, presets, compose, foreign state and dev links.

mod harness;

use std::fs;

use harness::*;

/// A VER2 IMG sector and the width of its entry-name field.
const IMG_SECTOR_BYTES: usize = 2048;
const IMG_NAME_BYTES: usize = 24;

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
    assert_eq!(report["format"], "mo2");
    assert_eq!(report["enabled"], 2);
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
    let profile = serde_json::json!({
        "version": 1,
        "name": "configs",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "alpha", "enabled": true, "load_order": 100, "config": configs[0].display().to_string()},
            {"id": "beta", "enabled": true, "load_order": 200, "config": configs[1].display().to_string()},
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
    assert_eq!(report["activated"], 0);
    assert_eq!(report["deactivated"], 1);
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
    for entry in profile["mods"].as_array().expect("mods")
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
fn declared_dependencies_are_reported_satisfied_and_block_a_run()
{
    let root = temp_root("declared-deps");
    write_declared_mod(&root, "app", "app", &["librarymod", "absentmod"]);
    write_declared_mod(&root, "library", "librarymod", &[]);
    let profiles = root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).expect("create profiles");
    let config = |id: &str| {
        root.join(".sa-mod-manager")
            .join("mods")
            .join(id)
            .join("mod.json")
            .display()
            .to_string()
    };
    let document = serde_json::json!({
        "version": 1,
        "name": "declared",
        "game_root": root.display().to_string(),
        "mods": [
            {"id": "app", "enabled": true, "load_order": 0, "config": config("app")},
            {"id": "library", "enabled": false, "load_order": 1, "config": config("library")},
        ]
    });
    fs::write(
        profiles.join("declared.json"),
        serde_json::to_string_pretty(&document).expect("serialize profile"),
    )
    .expect("write profile");

    let output = run(
        &root,
        &[
            "deps",
            "--game",
            root.to_str().expect("fixture path"),
            "--profile",
            "declared",
            "--declared",
            "--json",
        ],
    );
    let requirements: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse declared requirements");
    let status = |dependency: &str| {
        requirements
            .as_array()
            .expect("requirements array")
            .iter()
            .find(|requirement| requirement["dependency"] == dependency)
            .map(|requirement| requirement["status"].as_str().expect("status").to_string())
            .expect("requirement is listed")
    };
    assert_eq!(status("librarymod"), "available");
    assert_eq!(status("absentmod"), "missing");

    let output = run(
        &root,
        &[
            "deps",
            "--game",
            root.to_str().expect("fixture path"),
            "--profile",
            "declared",
            "--satisfy",
            "--json",
        ],
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("parse satisfy report");
    assert_eq!(report["enabled"].as_array().map(|rows| rows.len()), Some(1));
    assert_eq!(report["enabled"][0]["provider"], "library");

    // The remaining unsatisfied requirement blocks a run and names the evidence.
    let failed = run_expect_failure(
        &root,
        &[
            "prepare-run",
            "declared",
            "--game",
            root.to_str().expect("fixture path"),
        ],
    );
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&failed.stdout),
        String::from_utf8_lossy(&failed.stderr)
    );
    assert!(message.contains("declares required dependency `absentmod`"));
    assert!(!message.contains("provided by imported mod `library`"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn profile_key_patches_set_and_remove_keys_end_to_end()
{
    let root = temp_root("key-patch");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let modloader = root.join("modloader");
    fs::create_dir_all(&modloader).expect("create modloader");
    fs::write(
        modloader.join("modloader.ini"),
        b"[Folder.Config]\nProfile = Default\n",
    )
    .expect("write ini");
    fs::create_dir_all(root.join("data")).expect("create data");
    let target = root.join("data").join("settings.ini");
    let original = b"[health]\nmax=100\narmor=100\n[audio]\nmax=1\n";
    fs::write(&target, original).expect("write target");
    let game = root.display().to_string();

    run(&root, &["init", "--game", &game]);
    run(&root, &["profile-new", "patched", "--game", &game]);
    run(
        &root,
        &[
            "profile-patch",
            "patched",
            "data/settings.ini",
            "--op",
            "set-key",
            "--key",
            "max",
            "--value",
            "777",
            "--section",
            "health",
            "--game",
            &game,
        ],
    );
    run(
        &root,
        &[
            "profile-patch",
            "patched",
            "data/settings.ini",
            "--op",
            "remove-key",
            "--key",
            "armor",
            "--section",
            "health",
            "--game",
            &game,
        ],
    );
    // The preview applies the same patches in memory and never writes.
    let preview = run(
        &root,
        &[
            "profile-patches",
            "patched",
            "--preview",
            "data/settings.ini",
            "--game",
            &game,
        ],
    );
    let preview_text = String::from_utf8_lossy(&preview.stdout);
    assert!(
        preview_text.contains("max=777"),
        "preview shows the new value: {preview_text}"
    );
    assert_eq!(
        fs::read(&target).expect("read preview target"),
        original,
        "the preview does not write"
    );

    // Portable patch files carry the same map to another profile.
    let patch_file = root.join("patches.json");
    run(
        &root,
        &[
            "profile-export-patches",
            "patched",
            "--output",
            patch_file.to_str().expect("patch file path"),
            "--game",
            &game,
        ],
    );
    run(&root, &["profile-new", "imported-patches", "--game", &game]);
    run(
        &root,
        &[
            "profile-import-patches",
            "imported-patches",
            patch_file.to_str().expect("patch file path"),
            "--game",
            &game,
        ],
    );
    let imported = run(
        &root,
        &["profile-patches", "imported-patches", "--game", &game],
    );
    assert!(String::from_utf8_lossy(&imported.stdout).contains("data/settings.ini"));

    run(&root, &["prepare-run", "patched", "--game", &game]);
    let patched = fs::read_to_string(&target).expect("read patched file");
    assert_eq!(patched, "[health]\nmax=777\n[audio]\nmax=1\n");

    let journal = latest_journal(&root);
    run(
        &root,
        &["cleanup-run", &journal.display().to_string(), "--game", &game],
    );
    assert_eq!(
        fs::read(&target).expect("read restored file"),
        original,
        "cleanup restores the pre-run bytes"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn documentation_only_packages_are_refused_as_empty_imports()
{
    let root = temp_root("empty-import");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let package = root.join("link-only.zip");
    write_zip(
        &package,
        &[(
            "LINK.txt",
            b"Download the real package from https://example.invalid/mod".as_slice(),
        )],
    );
    let failed = run_expect_failure(
        &root,
        &[
            "import",
            package.to_str().expect("package path"),
            "--game",
            root.to_str().expect("fixture path"),
        ],
    );
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&failed.stdout),
        String::from_utf8_lossy(&failed.stderr)
    );
    assert!(
        message.contains("no installable content"),
        "the refusal explains the package is empty: {message}"
    );
    assert!(!root.join(".sa-mod-manager/mods").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn standalone_tool_packages_are_refused_with_tool_guidance()
{
    let root = temp_root("tool-package");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let package = root.join("downgrader.zip");
    write_zip(
        &package,
        &[
            ("IVDowngrader.exe", b"exe".as_slice()),
            ("IVDowngrader.exe.config", b"<config/>".as_slice()),
            ("Data/bin/ClonksCodingLib.dll", b"dll".as_slice()),
        ],
    );
    let failed = run_expect_failure(
        &root,
        &[
            "import",
            package.to_str().expect("package path"),
            "--game",
            root.to_str().expect("fixture path"),
        ],
    );
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&failed.stdout),
        String::from_utf8_lossy(&failed.stderr)
    );
    assert!(
        message.contains("standalone tool"),
        "the refusal names the tool: {message}"
    );
    assert!(!root.join(".sa-mod-manager/mods").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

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
        let ids: Vec<&str> = report["order"]
            .as_array()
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
        let edge = report["constraints"]
            .as_array()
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
// Real-world shape: `INTER 'QuantV' 2023 ReShade Presets` (D:/GTA 5/Graphics)
// ships Presets/QuantV_basic.ini and QuantV_cinematic.ini differing mainly in
// the top-level Techniques line and per-effect [*.fx] settings.
/// The two source folders the compose fixture builds.
const SAMPLE_COMPOSE_SOURCES: [&str; 2] = ["alpha_src", "beta_src"];
/// The two compose mods: id, source folder and load order.
const SAMPLE_COMPOSE_MODS: [(&str, &str, i32); 2] =
    [("alpha", "alpha_src", 100), ("beta", "beta_src", 200)];

#[test]
fn compose_builds_a_package_from_picked_files_with_provenance()
{
    let root = temp_root("compose");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let alpha = root.join("alpha_src");
    let beta = root.join("beta_src");
    for folder in SAMPLE_COMPOSE_SOURCES
    {
        fs::create_dir_all(root.join(folder).join("models").join("txd")).expect("create fixture");
    }
    fs::write(alpha.join("models").join("txd").join("skin.txd"), b"alpha-skin")
        .expect("write fixture");
    fs::write(beta.join("models").join("txd").join("skin.txd"), b"beta-skin")
        .expect("write fixture");
    fs::write(alpha.join("unique.txd"), b"unique").expect("write fixture");
    fs::write(alpha.join("vehicle.dff"), b"model").expect("write fixture");
    fs::write(beta.join("only_beta.txd"), b"beta-only").expect("write fixture");

    let state = root.join(".sa-mod-manager");
    let mut config_paths = Vec::new();
    for (id, folder, load_order) in SAMPLE_COMPOSE_MODS
    {
        let source = root.join(folder);
        let dir = state.join("mods").join(id);
        fs::create_dir_all(&dir).expect("create fixture");
        let config_path = dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","install_roots":[{{"source":".","target":".","kind":"direct","enabled":true}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        config_paths.push((load_order, config_path));
    }
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(
        profiles.join("stress.json"),
        format!(
            r#"{{"version":1,"name":"stress","mods":[{{"id":"alpha","enabled":true,"load_order":100,"config":"{}"}},{{"id":"beta","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
            config_paths[0].1.display().to_string().replace('\\', "\\\\"),
            config_paths[1].1.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    let root_text = root.to_str().expect("path");

    let winner_pack = root.join("winner_pack");
    run(
        &root,
        &[
            "compose",
            winner_pack.to_str().expect("path"),
            "--take",
            "models/txd/skin.txd",
            "--save-plan",
            "plan.json",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert_eq!(
        fs::read(winner_pack.join("models").join("txd").join("skin.txd"))
            .expect("read composed file"),
        b"beta-skin",
        "the profile winner is taken by default"
    );
    assert!(root.join("plan.json").is_file(), "the pick list is saved");

    // A saved plan replays the same selection.
    let replay_pack = root.join("replay_pack");
    run(
        &root,
        &[
            "compose",
            replay_pack.to_str().expect("path"),
            "--plan",
            "plan.json",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert_eq!(
        fs::read(replay_pack.join("models").join("txd").join("skin.txd"))
            .expect("read replayed file"),
        b"beta-skin",
    );
    let manifest =
        fs::read_to_string(root.join("winner_pack.compose.json")).expect("read manifest");
    assert!(manifest.contains("\"mod_id\": \"beta\""), "{manifest}");
    let readme = fs::read_to_string(winner_pack.join("README.txt")).expect("read provenance");
    assert!(readme.contains("Composition provenance"), "{readme}");
    assert!(readme.contains("models/txd/skin.txd <- beta"), "{readme}");

    let from_pack = root.join("from_pack");
    run(
        &root,
        &[
            "compose",
            from_pack.to_str().expect("path"),
            "--take",
            "models/txd/skin.txd",
            "--from",
            "alpha",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert_eq!(
        fs::read(from_pack.join("models").join("txd").join("skin.txd"))
            .expect("read composed file"),
        b"alpha-skin",
        "--from takes the named mod's copy"
    );

    // A --from pick the named mod does not provide says so, rather than
    // implying the mod was expected to carry it.
    let missing_pack = root.join("missing_pack");
    let missing = run(
        &root,
        &[
            "compose",
            missing_pack.to_str().expect("path"),
            "--take",
            "only_beta.txd",
            "--from",
            "alpha",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    let missing_text = String::from_utf8_lossy(&missing.stdout);
    assert!(
        missing_text.contains("only_beta.txd (not provided by alpha)"),
        "an --from miss says why: {missing_text}"
    );

    // A skip pattern curates the pick: family textures minus one target.
    let skip_pack = root.join("skip_pack");
    run(
        &root,
        &[
            "compose",
            skip_pack.to_str().expect("path"),
            "--take-family",
            "texture",
            "--skip",
            "models/txd/skin.txd",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(
        skip_pack.join("unique.txd").is_file(),
        "unskipped texture is copied"
    );
    assert!(
        !skip_pack.join("models").join("txd").join("skin.txd").exists(),
        "a skipped target is left out of the package"
    );

    let picked = root.join("picked_pack");
    let picked_output = run(
        &root,
        &[
            "compose",
            picked.to_str().expect("path"),
            "--take",
            "models/txd/skin.txd",
            "--import",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(String::from_utf8_lossy(&picked_output.stdout)
        .contains("imported composed package: picked_pack"));
    let listed = run(&root, &["mod", "list", "--json", "--game", root_text]);
    assert!(String::from_utf8_lossy(&listed.stdout).contains("picked_pack"));
    let profile = fs::read_to_string(root.join(".sa-mod-manager").join("profiles").join("stress.json"))
        .expect("read profile");
    assert!(profile.contains("picked_pack"), "{profile}");

    let assets = run(
        &root,
        &[
            "assets",
            "stress",
            "--family",
            "texture",
            "--json",
            "--game",
            root_text,
        ],
    );
    let assets = String::from_utf8_lossy(&assets.stdout);
    assert!(assets.contains("models/txd/skin.txd"), "{assets}");
    assert!(assets.contains("unique.txd"), "{assets}");
    assert!(
        !assets.contains("vehicle.dff"),
        "family filter lists only that family: {assets}"
    );

    let beta_assets = run(
        &root,
        &[
            "assets",
            "stress",
            "--from",
            "beta",
            "--json",
            "--game",
            root_text,
        ],
    );
    let beta_assets = String::from_utf8_lossy(&beta_assets.stdout);
    assert!(
        beta_assets.contains("models/txd/skin.txd"),
        "{beta_assets}"
    );
    assert!(
        !beta_assets.contains("unique.txd"),
        "the mod filter lists only that mod's targets: {beta_assets}"
    );

    let texture_pack = root.join("texture_pack");
    run(
        &root,
        &[
            "compose",
            texture_pack.to_str().expect("path"),
            "--take-family",
            "texture",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(texture_pack
        .join("models")
        .join("txd")
        .join("skin.txd")
        .is_file());
    assert!(texture_pack.join("unique.txd").is_file());
    assert!(
        !texture_pack.join("vehicle.dff").exists(),
        "an asset family pick takes only that family"
    );

    let empty_pack = root.join("empty_pack");
    let output = run(
        &root,
        &[
            "compose",
            empty_pack.to_str().expect("path"),
            "--take",
            "nothing/*.xyz",
            "--profile",
            "stress",
            "--game",
            root_text,
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("unmatched: nothing/*.xyz"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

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
    assert_eq!(preview["activated"], 1);
    assert_eq!(preview["applied"], false);
    let unmatched: Vec<&str> = preview["unmatched"]
        .as_array()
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
    for entry in profile["mods"].as_array().expect("mods")
    {
        if entry["id"] == "low_mod"
        {
            low_enabled = entry["enabled"].as_bool();
        }
    }
    assert_eq!(low_enabled, Some(true), "the foreign install enables the mod");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn dev_link_registers_a_working_folder_in_place()
{
    let root = temp_root("dev-link");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    let working = root.join("MyDevMod");
    fs::create_dir_all(working.join("data")).expect("create fixture");
    fs::write(working.join("data").join("handling.cfg"), b"data").expect("write fixture");
    let root_text = root.to_str().expect("path");
    run(&root, &["profile-new", "devp", root_text]);

    let output = run(
        &root,
        &[
            "dev-link",
            working.to_str().expect("path"),
            "--profile",
            "devp",
            "--target",
            "modloader/MyDevMod",
            "--game",
            root_text,
        ],
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("linked: mydevmod"));
    let state = root.join(".sa-mod-manager");
    assert!(state.join("mods").join("mydevmod").join("mod.json").is_file());
    assert!(
        !state.join("library").join("mydevmod").exists(),
        "dev links never copy into the library"
    );
    let profile = fs::read_to_string(state.join("profiles").join("devp.json"))
        .expect("read profile");
    assert!(profile.contains("\"mydevmod\""), "{profile}");

    // The run plan reads the live folder, so edits are picked up without a
    // re-import.
    fs::write(working.join("data").join("new.cfg"), b"new").expect("write edit");
    let plan = run(
        &root,
        &["plan-run", "devp", "--json", "--game", root_text],
    );
    let plan = String::from_utf8_lossy(&plan.stdout);
    assert!(plan.contains("modloader/MyDevMod"), "{plan}");
    assert!(
        plan.contains("\"files\": 2"),
        "the plan counts the edited folder's files: {plan}"
    );

    // The development inventory compares the linked counts with the folder now.
    let status = run(
        &root,
        &["dev-status", "devp", "--json", "--game", root_text],
    );
    let status: serde_json::Value =
        serde_json::from_slice(&status.stdout).expect("parse dev status");
    let package = &status[0];
    assert_eq!(package["id"], "mydevmod");
    assert_eq!(package["kind"], "dev");
    assert_eq!(package["recorded_files"], 1);
    assert_eq!(package["current_files"], 2);
    assert_eq!(package["in_profile"], true);
    assert_eq!(package["enabled"], true);
    let text = run(&root, &["dev-status", "devp", "--game", root_text]);
    assert!(
        String::from_utf8_lossy(&text.stdout).contains("changed: 1 -> 2 file(s)"),
        "{}",
        String::from_utf8_lossy(&text.stdout)
    );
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
    assert_eq!(report["activated"], 0);
    assert_eq!(report["deactivated"], 1);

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
        return report["order"]
            .as_array()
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
    for entry in document["mods"].as_array_mut().expect("mods")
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
    for entry in document["mods"].as_array_mut().expect("mods")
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
    for entry in document["mods"].as_array_mut().expect("mods")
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
    let ids: Vec<&str> = report["order"]
        .as_array()
        .expect("order")
        .iter()
        .map(|entry| entry["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["a", "b"]);
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn mod_repair_package_fixes_a_double_encoded_path()
{
    let root = temp_root("repair-package");
    let state = root.join(".sa-mod-manager").join("mods").join("moved");
    fs::create_dir_all(&state).expect("create mod state");
    let real = root.join("Anima\u{00e7}\u{00e3}o.rar");
    fs::write(&real, b"archive").expect("write archive");
    let mojibake = real
        .display()
        .to_string()
        .replace('\u{00e7}', "\u{00c3}\u{00a7}")
        .replace('\u{00e3}', "\u{00c3}\u{00a3}");
    let config_path = state.join("mod.json");
    fs::write(
        &config_path,
        serde_json::to_string_pretty(&serde_json::json!({
            "version": 1,
            "id": "moved",
            "package": mojibake,
            "enabled": true,
            "install_roots": []
        }))
        .expect("serialize config"),
    )
    .expect("write config");
    let game = root.to_str().expect("fixture path");
    let output = run(&root, &["mod", "repair-package", "moved", "--game", game]);
    let message = String::from_utf8_lossy(&output.stdout);
    assert!(message.contains("package path repaired"), "{message}");
    let written: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&config_path).expect("read config"),
    )
    .expect("parse config");
    assert_eq!(written["package"], real.display().to_string());
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The two dry-run edits that must be refused rather than applied.
const SAMPLE_DRY_RUN_EDITS: [&[&str]; 2] =
    [&["--rule", "high_mod", "low_mod"], &["--apply"]];

#[test]
fn a_load_order_dry_run_without_an_import_list_writes_nothing()
{
    // `--dry-run` previews an `--import-list`. Given with `--rule` or
    // `--apply` it was accepted and ignored: the command wrote the rule or the
    // solved order while the user had asked for a dry run.
    let root = temp_root("order-dry-run");
    write_two_mod_profile(&root, "dry", "low_mod", "high_mod");
    let game = root.to_str().expect("fixture path");
    let profile = root.join(".sa-mod-manager").join("profiles").join("dry.json");
    let before = fs::read(&profile).expect("read profile");

    for edit in SAMPLE_DRY_RUN_EDITS
    {
        let mut args = vec!["load-order", "dry", "--game", game];
        args.extend_from_slice(edit);
        args.push("--dry-run");
        let output = run_failing(&root, &args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("--dry-run"), "the refusal names the flag: {stderr}");
        assert_eq!(fs::read(&profile).expect("read profile"), before, "{edit:?} with --dry-run writes nothing");
    }
}

#[test]
fn a_save_set_dry_run_outside_gc_writes_nothing()
{
    // Only `saves set gc` previews. Every other subcommand took `--dry-run`
    // and ignored it: `saves set create x --empty --dry-run` created the set.
    let root = temp_root("save-set-dry-run");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.to_str().expect("fixture path");

    let output = run_failing(&root, &["saves", "set", "create", "probe", "--empty", "--dry-run", "--game", game]);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--dry-run"), "the refusal names the flag: {stderr}");
    assert!(
        !root.join(".sa-mod-manager").join("save-sets").join("probe").exists(),
        "a dry run creates no save set"
    );
}

#[test]
fn an_emulator_register_dry_run_registers_nothing()
{
    // Only `emulator launch` previews. `register` took --dry-run and ignored
    // it, replacing any profile registered under the same id.
    let root = temp_root("emulator-dry-run");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let emulator = root.join("emulator.exe");
    fs::write(&emulator, b"exe").expect("write emulator");
    let game = root.to_str().expect("fixture path");
    let register = [
        "emulator", "register", "--id", "probe", "--core", "pcsx2",
        "--executable", emulator.to_str().expect("emulator path"), "--dry-run", "--game", game,
    ];

    let output = run_failing(&root, &register);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--dry-run"), "the refusal names the flag: {stderr}");
    let status = run(&root, &["emulator", "status", "--json", "--game", game]);
    let status: serde_json::Value = serde_json::from_slice(&status.stdout).expect("parse status");
    assert_eq!(status["profiles"], serde_json::json!([]), "a dry run registers nothing");
}

#[test]
fn config_set_edits_a_config_saved_with_a_byte_order_mark()
{
    // Every settings reader takes a config.json saved with a UTF-8
    // byte-order mark (Windows PowerShell, Notepad), but `config set` parsed
    // it as plain JSON and refused it as invalid. The config is this test's
    // own, never the user's.
    let root = temp_root("config-set-bom");
    let config = root.join("config.json");
    fs::write(&config, "\u{feff}{\"allow_cloud_saves\": false}\n").expect("write config");

    let output = std::process::Command::new(binary())
        .current_dir(&root)
        .env("SA_MOD_MANAGER_CONFIG", &config)
        .env("SA_MOD_MANAGER_STATE_BACKUP_ROOT", root.join("state-backups"))
        .env("SA_MOD_MANAGER_NO_METADATA_FETCH", "1")
        .args(["config", "set", "allow_cloud_saves", "true"])
        .output()
        .expect("run sa-mod-manager");

    assert!(output.status.success(), "config set takes it: {}", String::from_utf8_lossy(&output.stderr));
    let text = fs::read_to_string(&config).expect("read config");
    let saved: serde_json::Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).expect("parse config");
    assert_eq!(saved["allow_cloud_saves"], serde_json::json!(true));
}

/// A derived archive written to a bare file name lands in the working folder.
/// `Path::parent` of `out.img` is the empty path, which is no directory, so
/// the command refused with "derived IMG output directory does not exist: ".
#[test]
fn an_img_entry_replaced_into_a_bare_file_name_lands_in_the_working_folder()
{
    let root = temp_root("img-bare-output");
    let sector = [0u8; IMG_SECTOR_BYTES];
    let mut archive = Vec::new();
    archive.extend_from_slice(b"VER2");
    archive.extend_from_slice(&1u32.to_le_bytes());
    archive.extend_from_slice(&1u32.to_le_bytes());
    archive.extend_from_slice(&1u16.to_le_bytes());
    archive.extend_from_slice(&0u16.to_le_bytes());
    let mut name = [0u8; IMG_NAME_BYTES];
    name[..b"infernus.dff".len()].copy_from_slice(b"infernus.dff");
    archive.extend_from_slice(&name);
    archive.resize(IMG_SECTOR_BYTES, 0);
    archive.extend_from_slice(&sector);
    fs::write(root.join("source.img"), &archive).expect("write archive");
    fs::write(root.join("new.dff"), b"model").expect("write payload");

    run(
        &root,
        &["asset", "replace", "source.img", "infernus.dff", "--payload", "new.dff", "--output", "out.img"],
    );

    assert!(root.join("out.img").is_file(), "the derived archive is written beside the source");
    run(&root, &["asset", "verify", "out.img"]);
    fs::remove_dir_all(&root).expect("remove fixture");
}
