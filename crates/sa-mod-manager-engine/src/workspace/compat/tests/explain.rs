//! Tests for how an explain query finds and describes a target.

use super::*;
use crate::prelude::FixtureValue;

#[test]
fn explain_queries_match_duplicated_runtime_names()
{
    assert!(is_target_query_match("modloader.asi", "modloader.asi"));
    assert!(is_target_query_match("vorbisFile.dll", "vorbisfile.dll"));
    assert!(is_target_query_match("plugins/d3d9.dll", "d3d9.dll"));
    assert!(!is_target_query_match("vorbisFile.dll", "d3d9.dll"));
}

#[test]
fn a_target_typed_from_the_game_folder_is_explained()
{
    // In a shell at the game folder, tab completion types `.\shared.asi`.
    // `explain shared.asi` named its providers and winner, but the same
    // file typed with `./` or `.\` matched nothing.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-explain-spelling-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create game");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
    ensure_state(&root).fixture("create state");
    let source = root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("create payload");
    fs::write(source.join("payload").join("shared.asi"), b"asi").fixture("write payload");
    let config = state_directory(&root).join("mods").join("m").join("mod.json");
    fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
    let mod_json = serde_json::json!({
        "version": 1,
        "id": "m",
        "package": "x",
        "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{"source": "payload", "target": ".", "kind": "asi", "enabled": true, "optional": false}]
    });
    fs::write(&config, mod_json.to_string()).fixture("write mod.json");
    add_mod_to_profile_json(&root, "default", &config).fixture("add the mod");

    for query in a_target_typed_from_the_game_folder_is_explained_cases()
    {
        let explanation = explain_target_with_diff(&root, "default", query, DifferenceDetail::Omit)
            .fixture("explain");
        assert_eq!(explanation.matches.len(), 1, "{query} names the deployed file");
        assert_eq!(explanation.matches.first().fixture("one match").winner, "m", "{query}");
    }
    let mods = mods_of_files(&root, "default").fixture("the files of the profile");
    assert_eq!(mods.get("shared.asi").map(String::as_str), Some("m"), "{mods:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}


/// Cases for `a_target_typed_from_the_game_folder_is_explained`, declared apart from the logic that reads them.
fn a_target_typed_from_the_game_folder_is_explained_cases() -> Vec<&'static str>
{
    return vec!["shared.asi", "./shared.asi", ".\\shared.asi", "./SHARED.ASI"];
}
#[test]
fn a_modloader_priority_is_explained_as_the_run_writes_it()
{
    // A run renders the profile's ModLoader section, with each folder's
    // priority (its override, or its rank in the load order). Explain read
    // the game's modloader.ini instead, which holds that section only once
    // a run of this profile wrote it: before the first run, or after a
    // cleanup, it showed no priority while the run wrote one.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-explain-priority-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create game");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
    ensure_state(&root).fixture("create state");
    let source = root.join("sources").join("pack");
    fs::create_dir_all(source.join("payload")).fixture("create payload");
    fs::write(source.join("payload").join("car.dff"), b"dff").fixture("write payload");
    let config = state_directory(&root).join("mods").join("pack").join("mod.json");
    fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
    let mod_json = serde_json::json!({
        "version": 1,
        "id": "pack",
        "package": "x",
        "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [{"source": "payload", "target": "modloader/pack", "kind": "modloader", "enabled": true, "optional": false}]
    });
    fs::write(&config, mod_json.to_string()).fixture("write mod.json");
    add_mod_to_profile_json(&root, "default", &config).fixture("add the mod");
    let state = state_directory(&root);
    let mut overrides = super::super::super::loader_priority::read_priority_overrides(&state, "default");
    super::super::super::loader_priority::set_folder_priority(&mut overrides, "pack", Some(PINNED_PRIORITY));
    super::super::super::loader_priority::write_priority_overrides(&state, "default", &overrides)
        .fixture("pin the folder's priority");

    let explanation = explain_target_with_diff(&root, "default", "car.dff", DifferenceDetail::Omit)
        .fixture("explain");

    assert_eq!(explanation.matches.len(), 1);
    let provider = explanation
        .matches
        .first()
        .and_then(|found| found.providers.first())
        .fixture("the match's provider");
    assert_eq!(provider.loader_priority, Some(PINNED_PRIORITY));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// The priority the test pins for its folder.
const PINNED_PRIORITY: i32 = 77;
