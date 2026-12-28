//! Tests for install roots as a run copies them: refused, missing, overridden, bootstrap and CLEO 5 plugin roots.

use super::*;

#[test]
fn missing_non_optional_source_warns_without_blocking()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-source-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).expect("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
    // The library source is there; only the root's `files` folder is not.
    // A library source gone altogether blocks instead (see part_24).
    let source_root = state.join("library").join("gone").join("source");
    fs::create_dir_all(&source_root).expect("create fixture");
    let config_dir = state.join("mods").join("gone");
    fs::create_dir_all(&config_dir).expect("create fixture");
    let config_path = config_dir.join("mod.json");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"gone","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
            source_root.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");
    fs::write(
        profiles.join("p.json"),
        format!(
            r#"{{"version":1,"name":"p","mods":[{{"id":"gone","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
            config_path.display().to_string().replace('\\', "\\\\")
        ),
    )
    .expect("write fixture");

    let outcome = preflight_profile(&root, "p", ForceMode::Unforced).expect("preflight runs");
    assert!(!outcome.is_blocked());
    assert!(outcome
        .warnings
        .iter()
        .any(|line| line.contains("source is missing")));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn bootstrap_roots_point_at_the_plan_and_install_commands()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-bootstrap-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(root.join("source").join("framework")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(root.join("source").join("framework").join("d3d9.dll"), b"proxy")
        .fixture("write fixture");
    let state = state_directory(&root);
    fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
    let config_path = state.join("mods").join("m").join("mod.json");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"framework","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
            root.join("source").display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    profile.mods.push(ProfileModEntry {
        id: "m".to_string(),
        enabled: true,
        load_order: SAMPLE_LOAD_ORDER,
        config: config_path,
        root_overrides: std::collections::BTreeMap::new(),
    });
    write_profile_json(&root, &profile).fixture("write profile");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
    let warning = report
        .warnings
        .iter()
        .find(|warning| warning.contains("brings loader files, which a run does not copy"))
        .fixture("loader files are warned about");
    assert!(warning.contains("bootstrap-plan p"), "{warning}");
    assert!(warning.contains("bootstrap-install m"), "{warning}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_root_the_run_would_refuse_blocks_the_run_before_any_copy()
{
    // A run refuses a root whose source or target leaves its folder, but
    // only once it reaches that root: everything before it was copied and
    // then rolled back. Preflight skipped such a root without a word.
    // Like an unreadable mod.json, it now blocks the run up front.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-unsafe-root-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let profiles = state.join("profiles");
    fs::create_dir_all(&profiles).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let source = state.join("library").join("m").join("source");
    fs::create_dir_all(source.join("files")).fixture("create fixture");
    fs::write(source.join("files").join("a.cs"), b"x").fixture("write fixture");
    let config_dir = state.join("mods").join("m");
    fs::create_dir_all(&config_dir).fixture("create fixture");
    let config_path = config_dir.join("mod.json");
    fs::write(
        &config_path,
        serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [{"source": "files", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
        })
        .to_string(),
    )
    .fixture("write fixture");
    // A target override saved before targets were checked when set.
    fs::write(
        profiles.join("p.json"),
        serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [{
                "id": "m",
                "enabled": true,
                // literal: allow: the fixture value is the specimen under judgment
                "load_order": 100,
                "config": config_path.display().to_string(),
                "root_overrides": {"files": {"target": "../outside"}}
            }]
        })
        .to_string(),
    )
    .fixture("write fixture");

    let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight runs");
    assert!(outcome.is_blocked(), "{:?}", outcome.warnings);
    assert!(
        outcome.blockers.iter().any(|line| line.contains("../outside")),
        "{:?}",
        outcome.blockers
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_profile_root_setting_follows_its_root_or_is_reported()
{
    // A profile keys its per-root settings by the root's exact source
    // spelling. An update that re-cased a root (`CLEO` -> `cleo`, one
    // folder on Windows) silently dropped the setting, and one that
    // renamed a root left it matching nothing, so a root the owner had
    // disabled was deployed again without a word.
    let roots = vec![ModInstallRootJson {
        source: "cleo".to_string(),
        target: "cleo".to_string(),
        kind: "cleo".to_string(),
        enabled: true,
        optional: false,
    }];
    let mut overrides = BTreeMap::new();
    overrides.insert(
        "CLEO".to_string(),
        ProfileRootOverride { enabled: Some(false), target: None },
    );
    assert!(
        crate::planning::effective_install_roots(&roots, &overrides).is_empty(),
        "the disabled root stays disabled whatever its case"
    );

    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-orphan-override-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let source = state.join("library").join("m").join("source");
    fs::create_dir_all(source.join("Optional").join("HD Textures")).fixture("create fixture");
    fs::write(source.join("Optional").join("HD Textures").join("a.txd"), b"x").fixture("write fixture");
    let config = state.join("mods").join("m").join("mod.json");
    fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
    fs::write(
        &config,
        serde_json::json!({
            "version": 1, "id": "m", "package": "x",
            "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": "Optional/HD Textures", "target": "modloader/hd", "kind": "modloader", "enabled": true, "optional": true}]
        })
        .to_string(),
    )
    .fixture("write fixture");
    // The setting the owner made before the update renamed the root.
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({
            "version": 1, "name": "p",
            // literal: allow: the fixture value is the specimen under judgment
            "mods": [{"id": "m", "enabled": true, "load_order": 100, "config": config.display().to_string(),
                      "root_overrides": {"Optional/HD": {"enabled": false}}}]
        })
        .to_string(),
    )
    .fixture("write fixture");

    let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
    assert!(
        outcome.warnings.iter().any(|line| line.contains("Optional/HD")),
        "the orphaned setting is named: {:?}",
        outcome.warnings
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_mod_sourced_from_the_game_folder_is_refused_even_forced()
{
    // A mod whose source is the game folder (a dev link made before such
    // links were refused, or a hand-edited mod.json) passed preflight: a
    // run copied the whole game into the mod's target, the manager's
    // environments, library and journals included, so each run held the
    // game again. Forcing a run must not allow that either. A mod's own
    // library and a folder in the game (a mod used in place) still pass.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-game-source-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let library = state.join("library").join("lib").join("source");
    fs::create_dir_all(&library).fixture("create fixture");
    fs::write(library.join("lib.dat"), b"lib").fixture("write fixture");
    let in_place = root.join("scripts");
    fs::create_dir_all(&in_place).fixture("create fixture");
    let sources = [("whole", root.clone()), ("state", state.clone()), ("lib", library), ("local", in_place)];
    let mut members: BTreeMap<&str, serde_json::Value> = BTreeMap::new();
    for (id, source) in &sources
    {
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
        let document = serde_json::json!({
            "version": 1, "id": id, "package": source.display().to_string(), "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": ".", "target": format!("modloader/{id}"), "kind": "modloader", "enabled": true, "optional": false}]
        });
        fs::write(&config, document.to_string()).fixture("write fixture");
        members.insert(id, serde_json::json!({"id": id, "enabled": true, "config": config.display().to_string()}));
    }
    let write_profile = |name: &str, ids: &[&str]| {
        let picked: Vec<&serde_json::Value> = ids.iter().filter_map(|id| members.get(id)).collect();
        let profile = serde_json::json!({"version": 1, "name": name, "mods": picked});
        fs::write(state.join("profiles").join(format!("{name}.json")), profile.to_string()).fixture("write fixture");
    };
    write_profile("whole", &["whole"]);
    write_profile("state", &["state"]);
    write_profile("fine", &["lib", "local"]);

    for profile in ["whole", "state"]
    {
        let refused = preflight_profile(&root, profile, ForceMode::Forced);
        let message = refused.err().map_or_else(String::new, |err| err.to_string());
        assert!(message.contains("copies from"), "{profile}: {message}");
    }
    let fine = preflight_profile(&root, "fine", ForceMode::Unforced).fixture("preflight");
    assert!(fine.blockers.is_empty(), "{:?}", fine.blockers);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_plugin_imported_for_cleo_5_on_a_cleo_4_game_is_named()
{
    // A mod imported before plugins followed the installed CLEO keeps its
    // `CLEO/cleo_plugins` root. On a CLEO 4 game nothing loads from
    // there, and a run deployed it without a word.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-cleo4-plugin-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(root.join("CLEO.asi"), b"cleo4").fixture("write fixture");
    fs::create_dir_all(root.join("CLEO")).fixture("create fixture");
    let source = state.join("library").join("ini").join("source");
    fs::create_dir_all(&source).fixture("create fixture");
    fs::write(source.join("IniFiles.cleo"), b"plugin").fixture("write fixture");
    let config = state.join("mods").join("ini").join("mod.json");
    fs::create_dir_all(state.join("mods").join("ini")).fixture("create fixture");
    let document = serde_json::json!({
        "version": 1, "id": "ini", "package": "x", "source_root": source.display().to_string(), "enabled": true,
        "install_roots": [{"source": "IniFiles.cleo", "target": "CLEO/cleo_plugins", "kind": "cleo_plugins", "enabled": true, "optional": false}]
    });
    fs::write(&config, document.to_string()).fixture("write fixture");
    let profile = serde_json::json!({"version": 1, "name": "p", "mods": [{"id": "ini", "enabled": true, "config": config.display().to_string()}]});
    fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

    let named = report
        .warnings
        .iter()
        .any(|warning| warning.contains("loads plugins from") && warning.contains("profile-root-target p ini IniFiles.cleo CLEO"));
    assert!(named, "{:?}", report.warnings);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn the_cleo_4_plugin_fix_quotes_a_source_with_spaces()
{
    // The suggested `profile-root-target` command carried the install
    // root as typed, so a root with a space split into two arguments and
    // the command it named failed.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-cleo4-spaced-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(root.join("CLEO.asi"), b"cleo4").fixture("write fixture");
    fs::create_dir_all(root.join("CLEO")).fixture("create fixture");
    let source = state.join("library").join("ini").join("source");
    fs::create_dir_all(&source).fixture("create fixture");
    fs::write(source.join("Ini Files.cleo"), b"plugin").fixture("write fixture");
    let config = state.join("mods").join("ini").join("mod.json");
    fs::create_dir_all(state.join("mods").join("ini")).fixture("create fixture");
    let document = serde_json::json!({
        "version": 1, "id": "ini", "package": "x", "source_root": source.display().to_string(), "enabled": true,
        "install_roots": [{"source": "Ini Files.cleo", "target": "CLEO/cleo_plugins", "kind": "cleo_plugins", "enabled": true, "optional": false}]
    });
    fs::write(&config, document.to_string()).fixture("write fixture");
    let profile = serde_json::json!({"version": 1, "name": "p", "mods": [{"id": "ini", "enabled": true, "config": config.display().to_string()}]});
    fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

    let quoted = report
        .warnings
        .iter()
        .any(|warning| warning.contains("`profile-root-target p ini \"Ini Files.cleo\" CLEO`"));
    assert!(quoted, "{:?}", report.warnings);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_selected_option_root_deploys_even_when_marked_optional()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-optional-selected-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let source = state.join("library").join("font").join("source");
    fs::create_dir_all(source.join("1080p +").join("data")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(source.join("1080p +").join("data").join("fonts.dat"), b"font")
        .fixture("write fixture");
    let config_path = state.join("mods").join("font").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("config parent"))
        .fixture("create fixture");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"font","package":"x","source_root":"{}","enabled":true,"shape":"mixed","review":"auto","included_options":["1080p +"],"install_roots":[{{"source":"1080p +/data/fonts.dat","target":"modloader/100_font","kind":"modloader","enabled":true,"optional":true}}],"available_options":["720p","1080p +"]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    profile.mods.push(ProfileModEntry {
        id: "font".to_string(),
        enabled: true,
        load_order: FIRST_LOAD_ORDER,
        config: config_path,
        root_overrides: std::collections::BTreeMap::new(),
    });
    write_profile_json(&root, &profile).fixture("write profile");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
    assert!(
        !report
            .warnings
            .iter()
            .any(|warning| warning.contains("installs nothing")),
        "a selected option root is deployable: {:?}",
        report.warnings
    );
    assert!(
        !report
            .warnings
            .iter()
            .any(|warning| warning.contains("source is missing")),
        "its source is checked like any other root: {:?}",
        report.warnings
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
