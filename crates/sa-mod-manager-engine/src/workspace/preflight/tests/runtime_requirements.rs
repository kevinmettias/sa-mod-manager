//! Tests for missing San Andreas runtimes, a missing ASI loader and folders `ModLoader` would skip.

use super::*;

#[test]
fn plugins_on_a_game_without_an_asi_loader_are_reported()
{
    // No .asi loads without an ASI loader, ModLoader and CLEO included. A
    // profile deploying SilentPatchSA.asi onto a game that has only its
    // own vorbisFile.dll passed preflight without a word, and the plugin
    // never loaded.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-asi-loader-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(root.join("vorbisFile.dll"), b"the game's own").fixture("write fixture");
    let source = state.join("library").join("patch").join("source");
    fs::create_dir_all(source.join("Patch")).fixture("create fixture");
    fs::write(source.join("Patch").join("SilentPatchSA.asi"), b"asi").fixture("write fixture");
    let config = state.join("mods").join("patch").join("mod.json");
    fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
    fs::write(
        &config,
        serde_json::json!({
            "version": 1, "id": "patch", "package": "x",
            "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": "Patch", "target": ".", "kind": "asi", "enabled": true, "optional": false}]
        })
        .to_string(),
    )
    .fixture("write fixture");
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({
            "version": 1, "name": "p",
            // literal: allow: the fixture value is the specimen under judgment
            "mods": [{"id": "patch", "enabled": true, "load_order": 100, "config": config.display().to_string()}]
        })
        .to_string(),
    )
    .fixture("write fixture");
    let loader_missing = |outcome: &PreflightOutcome| {
        return outcome.warnings.iter().any(|line| line.contains("needs the ASI loader DLL"));
    };

    let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
    assert!(loader_missing(&outcome), "the missing loader is named: {:?}", outcome.warnings);

    // Silent's ASI loader keeps the game's library as vorbisHooked.dll.
    fs::write(root.join("vorbisHooked.dll"), b"the game's own").fixture("write fixture");
    let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
    assert!(!loader_missing(&outcome), "an installed loader is enough: {:?}", outcome.warnings);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_folder_the_inherited_modloader_profile_skips_is_reported()
{
    // The run's ModLoader profile inherits the user's active one, and
    // ModLoader adds a parent's IgnoreMods to its child's: no child can
    // load a folder its parent ignores. A parent's ExcludeAllMods is
    // inherited as well, and then only its IncludeMods load. An enabled
    // mod in either case was copied by every run and never loaded, and
    // preflight said nothing.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-inherited-ignore-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::create_dir_all(root.join("modloader")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(root.join("vorbisHooked.dll"), b"the game's own").fixture("write fixture");
    fs::write(root.join("modloader.asi"), b"asi").fixture("write fixture");
    let source = state.join("library").join("skygfx").join("source");
    fs::create_dir_all(source.join("SkyGfx")).fixture("create fixture");
    fs::write(source.join("SkyGfx").join("skygfx.asi"), b"asi").fixture("write fixture");
    let config = state.join("mods").join("skygfx").join("mod.json");
    fs::create_dir_all(state.join("mods").join("skygfx")).fixture("create fixture");
    fs::write(
        &config,
        serde_json::json!({
            "version": 1, "id": "skygfx", "package": "x",
            "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": "SkyGfx", "target": "modloader/SkyGfx", "kind": "modloader", "enabled": true, "optional": false}]
        })
        .to_string(),
    )
    .fixture("write fixture");
    fs::write(
        state.join("profiles").join("p.json"),
        serde_json::json!({
            "version": 1, "name": "p",
            // literal: allow: the fixture value is the specimen under judgment
            "mods": [{"id": "skygfx", "enabled": true, "load_order": 100, "config": config.display().to_string()}]
        })
        .to_string(),
    )
    .fixture("write fixture");
    let ini = root.join("modloader").join("modloader.ini");
    let warned = |root: &Path, needle: &str| {
        let outcome = preflight_profile(root, "p", ForceMode::Unforced).fixture("preflight");
        return outcome
            .warnings
            .iter()
            .any(|line| line.contains("SkyGfx") && line.contains(needle));
    };

    // The user switched a folder pattern off in their own profile.
    fs::write(&ini, "[Folder.Config]\r\nProfile = Mine\r\n\r\n[Profiles.Mine.IgnoreMods]\r\nsky*\r\n")
        .fixture("write fixture");
    assert!(warned(&root, "IgnoreMods"), "the inherited ignore is named");
    assert!(warned(&root, "`sky*`"), "the entry to remove is named as written");

    // The user's profile loads only what it includes; its parent sets that.
    fs::write(
        &ini,
        "[Profiles.Base.Config]\r\nExcludeAllMods = true\r\n\r\n[Profiles.Default.Config]\r\nParents = Base\r\n\r\n[Profiles.Default.IncludeMods]\r\nOther Mod\r\n",
    )
    .fixture("write fixture");
    assert!(warned(&root, "ExcludeAllMods"), "the inherited exclusion is named");

    // Included by name, in any case, the folder loads.
    fs::write(
        &ini,
        "[Profiles.Default.Config]\r\nExcludeAllMods = true\r\n\r\n[Profiles.Default.IncludeMods]\r\nskygfx\r\n",
    )
    .fixture("write fixture");
    assert!(!warned(&root, "ExcludeAllMods"), "an included folder loads");

    // Nothing ignores it: no warning.
    fs::write(&ini, "[Profiles.Default.IgnoreMods]\r\nOther Mod\r\n").fixture("write fixture");
    let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
    assert!(
        !outcome.warnings.iter().any(|line| line.contains("SkyGfx")),
        "a folder nothing ignores is not reported: {:?}",
        outcome.warnings
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn the_missing_asi_loader_warning_agrees_with_what_it_names()
{
    // With one thing needing an ASI loader the warning read "ModLoader
    // need the ASI loader DLL".
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-asi-loader-verb-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(state.join("profiles")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let write_mod = |id: &str, file: &str, target: &str, kind: &str| {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(source.join(file), id).fixture("write fixture");
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
        let document = serde_json::json!({
            "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": ".", "target": target, "kind": kind, "enabled": true, "optional": false}]
        });
        fs::write(&config, document.to_string()).fixture("write fixture");
        return serde_json::json!({"id": id, "enabled": true, "config": config.display().to_string()});
    };
    let car = write_mod("car", "car.dff", "modloader/car", "modloader");
    let plugin = write_mod("plugin", "plugin.asi", ".", "asi");
    let warning_for = |mods: Vec<serde_json::Value>| {
        let profile = serde_json::json!({"version": 1, "name": "p", "mods": mods});
        fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");
        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        return report.warnings.into_iter().find(|warning| warning.contains("which is not in this game")).unwrap_or_default();
    };

    let one = warning_for(vec![car.clone()]);
    assert!(one.starts_with("ModLoader needs the ASI loader DLL"), "{one}");
    let two = warning_for(vec![car, plugin]);
    assert!(two.contains(" need the ASI loader DLL"), "{two}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_modloader_mod_on_a_game_without_modloader_is_warned()
{
    // A ModLoader mod installs into `modloader/<folder>`, which only the
    // ModLoader ASI reads. On a game without it the run copied the files,
    // preflight passed without a word and the mod never loaded.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-no-modloader-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let source = state.join("library").join("car").join("source");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(source.join("payload").join("infernus.dff"), b"car").fixture("write fixture");
    let config = state.join("mods").join("car").join("mod.json");
    fs::create_dir_all(config.parent().fixture("config parent")).fixture("create fixture");
    let mod_json = serde_json::json!({
        "version": 1, "id": "car", "package": "x", "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{"source": "payload", "target": "modloader/100_car", "kind": "modloader", "enabled": true, "optional": false}]
    });
    fs::write(&config, mod_json.to_string()).fixture("write fixture");
    let profile = ProfileJson {
        name: "p".to_string(),
        mods: vec![ProfileModEntry {
            id: "car".to_string(),
            enabled: true,
            load_order: FIRST_LOAD_ORDER,
            config,
            root_overrides: std::collections::BTreeMap::new(),
        }],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write profile");
    let warns = |root: &std::path::Path| {
        let report = preflight_profile(root, "p", ForceMode::Unforced).fixture("preflight");
        return report.warnings.iter().any(|line| line.contains("ModLoader is not installed"));
    };

    assert!(warns(&root), "the missing loader is reported");
    fs::write(root.join("modloader.asi"), b"loader").fixture("install the loader");
    assert!(!warns(&root), "an installed loader is not reported");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_cleo_mod_on_a_game_without_cleo_is_warned()
{
    // A CLEO script runs only under the CLEO library. On a game without
    // CLEO.asi the run copied the scripts into CLEO/ and preflight passed.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-no-cleo-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    let source = state.join("library").join("trainer").join("source");
    fs::create_dir_all(source.join("CLEO")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::write(source.join("CLEO").join("trainer.cs"), b"cs").fixture("write fixture");
    let config = state.join("mods").join("trainer").join("mod.json");
    fs::create_dir_all(config.parent().fixture("config parent")).fixture("create fixture");
    let mod_json = serde_json::json!({
        "version": 1, "id": "trainer", "package": "x", "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{"source": "CLEO", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
    });
    fs::write(&config, mod_json.to_string()).fixture("write fixture");
    let profile = ProfileJson {
        name: "p".to_string(),
        mods: vec![ProfileModEntry {
            id: "trainer".to_string(),
            enabled: true,
            load_order: FIRST_LOAD_ORDER,
            config,
            root_overrides: std::collections::BTreeMap::new(),
        }],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write profile");
    let warns = |root: &std::path::Path| {
        let report = preflight_profile(root, "p", ForceMode::Unforced).fixture("preflight");
        return report.warnings.iter().any(|line| line.contains("CLEO is not installed"));
    };

    assert!(warns(&root), "the missing CLEO library is reported");
    fs::write(root.join("CLEO.asi"), b"cleo").fixture("install CLEO");
    assert!(!warns(&root), "an installed CLEO library is not reported");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_runtime_the_profile_deploys_itself_is_not_reported_missing()
{
    // CLEO.asi is an ordinary ASI a run copies: a profile carrying the CLEO
    // library deploys it beside the scripts, so it is there while the game
    // runs, as GTA IV's loader check already counts a deployed loader.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-preflight-cleo-deployed-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let state = state_directory(&root);
    let mut mods = Vec::new();
    for (id, folder, file, target, kind) in a_runtime_the_profile_deploys_itself_is_not_reported_missing_cases()
    {
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join(folder)).fixture("create fixture");
        fs::write(source.join(folder).join(file), id).fixture("write fixture");
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(config.parent().fixture("config parent")).fixture("create fixture");
        let mod_json = serde_json::json!({
            "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [{"source": folder, "target": target, "kind": kind, "enabled": true, "optional": false}]
        });
        fs::write(&config, mod_json.to_string()).fixture("write fixture");
        mods.push(ProfileModEntry {
            id: id.to_string(),
            enabled: true,
            load_order: FIRST_LOAD_ORDER,
            config,
            root_overrides: std::collections::BTreeMap::new(),
        });
    }
    let profile = ProfileJson {
        name: "p".to_string(),
        mods,
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write profile");

    let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

    assert!(
        !report.warnings.iter().any(|line| line.contains("CLEO is not installed")),
        "the profile deploys CLEO.asi itself: {:?}",
        report.warnings
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `a_runtime_the_profile_deploys_itself_is_not_reported_missing`, declared apart from the logic that reads them.
pub(super) fn a_runtime_the_profile_deploys_itself_is_not_reported_missing_cases() -> Vec<(&'static str, &'static str, &'static str, &'static str, &'static str)>
{
    return vec![ ("trainer", "CLEO", "trainer.cs", "CLEO", "cleo"), ("cleolib", "lib", "CLEO.asi", ".", "asi"),];
}
