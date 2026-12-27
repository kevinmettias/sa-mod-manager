//! Tests that CLEO, ModLoader and loader-proxy files route to their own components and roots.

use super::*;

#[cfg(test)]
/// Fixture values: the detected install candidate is what this names.
const SAMPLE_FILE_BYTES: u64 = 100;

#[test]
fn cleo5_script_and_compat_scripts_route_to_cleo()
{
    for path in cleo5_script_and_compat_scripts_route_to_cleo_cases()
    {
        assert_eq!(
            component_paths(path),
            BTreeSet::from([Component::CLEO]),
            "{path} should be a CLEO script"
        );
    }
}

/// Cases for `cleo5_script_and_compat_scripts_route_to_cleo`, declared apart from the logic that reads them.
fn cleo5_script_and_compat_scripts_route_to_cleo_cases() -> Vec<&'static str>
{
    return vec!["cleo/speedo.cs", "cleo/legacy.cs4", "cleo/older.cs3"];
}

#[test]
fn a_cleo_config_beside_its_script_joins_the_cleo_root()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-cleo-config-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("pack");
    std::fs::create_dir_all(source.join("Interface HD").join("cleo"))
        .expect("create fixture");
    std::fs::create_dir_all(source.join("Interface HD").join("data"))
        .expect("create fixture");
    std::fs::write(
        source
            .join("Interface HD")
            .join("cleo")
            .join("Enhance ParticleTXD (Junior_Djjr).cs"),
        b"script",
    )
    .expect("write fixture");
    std::fs::write(
        source
            .join("Interface HD")
            .join("cleo")
            .join("Enhance ParticleTXD.ini"),
        b"[settings]\n",
    )
    .expect("write fixture");
    std::fs::write(
        source.join("Interface HD").join("data").join("fonts.dat"),
        b"data",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    let cleo: Vec<&crate::prelude::InstallCandidate> = report
        .install_candidates
        .iter()
        .filter(|candidate| candidate.source_root == "Interface HD/cleo")
        .collect();
    let [cleo_root] = cleo.as_slice() else
    {
        panic!("one CLEO root, not a folder plus a config root: {} found", cleo.len());
    };
    assert!(cleo_root.component_paths.contains(&Component::CLEO));
    assert!(
        cleo_root
            .file_paths
            .iter()
            .any(|path| path.ends_with("Enhance ParticleTXD.ini")),
        "the config belongs to the CLEO root: {:?}",
        cleo_root.file_paths
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn the_mod_loader_distribution_installs_into_the_loader_folder()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-loader-dist-{}-{}",
        std::process::id(),
        crate::prelude::unix_now()
    ));
    let game = root.join("game");
    std::fs::create_dir_all(&game).expect("create fixture");
    std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
    let source = root.join("pack");
    std::fs::create_dir_all(source.join("modloader").join(".data").join("plugins"))
        .expect("create fixture");
    std::fs::write(source.join("modloader.asi"), b"loader").expect("write fixture");
    std::fs::write(
        source
            .join("modloader")
            .join(".data")
            .join("plugins")
            .join("std.data.dll"),
        b"plugin",
    )
    .expect("write fixture");
    std::fs::write(
        source.join("modloader").join(".data").join("modloader.ini.0"),
        b"[config]\n",
    )
    .expect("write fixture");
    std::fs::write(
        source.join("Readme.txt"),
        "Then just extract *modloader.asi* and *modloader* folder into your game directory.\n",
    )
    .expect("write fixture");
    let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
    assert!(
        !report
            .install_candidates
            .iter()
            .any(|candidate| candidate
                .source_root
                .to_ascii_lowercase()
                .starts_with("modloader/")),
        "the loader's own .data is not a mod sandbox"
    );
    let loader = report
        .install_candidates
        .iter()
        .find(|candidate| candidate.source_root.eq_ignore_ascii_case("modloader"))
        .expect("one runtime tree");
    assert_eq!(loader.target_strategy, "loader root");
    let options = crate::prelude::CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = crate::prelude::build_install_plan(&report, &options);
    let tree = plan
        .operations
        .iter()
        .find(|operation| operation.source_root == "modloader")
        .expect("the loader tree operation");
    assert_eq!(tree.target_root, game.join("modloader"));
    assert!(
        tree.notes
            .iter()
            .any(|note| note.contains("readme evidence")),
        "the author's sentence confirms the global target: {:?}",
        tree.notes
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn cleo_modules_and_saves_route_to_their_own_components()
{
    let modules = component_paths("cleo/cleo_modules/shared.txt");
    assert!(
        modules.contains(&Component::CLEO_MODULES),
        "cleo_modules file should be a CLEO module, got {modules:?}"
    );
    assert!(!modules.contains(&Component::CLEO));

    let saves = component_paths("cleo/cleo_saves/slot1.sav");
    assert!(
        saves.contains(&Component::CLEO_SAVES),
        "cleo_saves file should be CLEO save data, got {saves:?}"
    );
    assert!(!saves.contains(&Component::CLEO));
}

#[test]
fn cleo_plugin_routes_to_plugin_component_not_script()
{
    // A .cleo plugin, whether loose or already under cleo_plugins/.
    for path in cleo_plugin_routes_to_plugin_component_not_script_cases()
    {
        let found = component_paths(path);
        assert!(
            found.contains(&Component::CLEO_PLUGIN),
            "{path} should be a CLEO plugin, got {found:?}"
        );
        assert!(
            !found.contains(&Component::CLEO),
            "{path} must not also be a plain CLEO script"
        );
    }
}

/// Cases for `cleo_plugin_routes_to_plugin_component_not_script`, declared apart from the logic that reads them.
fn cleo_plugin_routes_to_plugin_component_not_script_cases() -> Vec<&'static str>
{
    return vec!["cleo/SA.IniFiles.cleo", "cleo/cleo_plugins/SA.Audio.cleo"];
}

#[test]
fn text_key_and_cleo_text_folder_route_to_cleo_text()
{
    for path in text_key_and_cleo_text_folder_route_to_cleo_text_cases()
    {
        assert_eq!(
            component_paths(path),
            BTreeSet::from([Component::CLEO_TEXT]),
            "{path} should be CLEO text"
        );
    }
}

/// Cases for `text_key_and_cleo_text_folder_route_to_cleo_text`, declared apart from the logic that reads them.
fn text_key_and_cleo_text_folder_route_to_cleo_text_cases() -> Vec<&'static str>
{
    return vec!["cleo/cleo_text/string_list.fxt", "cleo_text/lang.fxt", "loose.fxt",];
}

#[test]
fn modloader_tree_is_found_below_wrapper_folders()
{
    let candidate = detect_install_candidate(
        "Author Pack/To copy to game folder/modloader/My Mod/data/handling.cfg",
        SAMPLE_FILE_BYTES,
        None,
    )
    .expect("a nested modloader tree is still ModLoader content");
    assert_eq!(
        candidate.source_root,
        "Author Pack/To copy to game folder/modloader/My Mod"
    );
    assert_eq!(candidate.target_strategy, "modloader content");
    assert!(candidate.component_paths.contains(&Component::MODLOADER_CONTENT));
}

#[test]
fn loader_proxy_dll_at_the_package_root_is_a_bootstrap_candidate()
{
    let candidate = detect_install_candidate("vorbisFile.dll", SAMPLE_FILE_BYTES, None)
        .expect("a known loader DLL is detected");
    assert_eq!(candidate.source_root, "vorbisFile.dll");
    assert_eq!(candidate.target_strategy, "game root");

    // The ModLoader ASI is the loader itself: an ASI loader must find it at
    // the game root before `modloader/` can do anything.
    let loader_asi = detect_install_candidate("modloader.asi", SAMPLE_FILE_BYTES, None)
        .expect("the ModLoader ASI is the loader");
    assert_eq!(loader_asi.source_root, "modloader.asi");
    assert_eq!(loader_asi.target_strategy, "game root");

    // A DLL inside a subfolder is not the root loader and must not be
    // promoted to a game-root bootstrap step.
    let nested = detect_install_candidate("wrapper/vorbisFile.dll", SAMPLE_FILE_BYTES, None);
    assert!(
        nested
            .map(|candidate| candidate.target_strategy != "game root")
            .unwrap_or(true),
        "a nested DLL must not claim the game root"
    );
}

#[test]
fn detection_conventions_come_from_package_content_rules()
{
    use crate::capabilities::package_store::CompatibilitySpec;
    let empty = CompatibilitySpec::default();
    for path in ["streaming.ini", "main.scm", "infernus.dff", "anims.vpp_pc"]
    {
        assert!(
            detect_install_candidate_with_rules(path, SAMPLE_FILE_BYTES, None, Some(&empty)).is_none(),
            "{path} is not detected without package content rules"
        );
    }
    let mut compatibility = CompatibilitySpec::default();
    compatibility
        .content
        .plugin_config_names
        .push("streaming".to_string());
    compatibility
        .content
        .script_replacement_suffixes
        .push(".scm".to_string());
    compatibility.content.image_replacement_folder = Some("gta3.img".to_string());
    compatibility
        .content
        .image_replacement_suffixes
        .push(".dff".to_string());
    compatibility
        .content
        .wholesale_archive_suffixes
        .push(".vpp_pc".to_string());
    let config = detect_install_candidate_with_rules(
        "streaming.ini",
        SAMPLE_FILE_BYTES,
        None,
        Some(&compatibility),
    )
    .expect("package config rule detects the ini file");
    assert_eq!(
        config.target,
        routed(&Component::ASI)
            .expect("the loaded component rules route ASI plugins")
    );
    assert_eq!(config.target.label(), "same target as plugin");
    let script = detect_install_candidate_with_rules(
        "main.scm",
        SAMPLE_FILE_BYTES,
        None,
        Some(&compatibility),
    )
    .expect("package script rule detects the script");
    assert_eq!(
        script.target,
        routed(&Component::MODLOADER)
            .expect("the loaded component rules route loader content")
    );
    let image = detect_install_candidate_with_rules(
        "models/gta3.img/infernus.dff",
        SAMPLE_FILE_BYTES,
        None,
        Some(&compatibility),
    )
    .expect("package image rules detect the model");
    assert_eq!(
        image.target,
        routed(&Component::MODLOADER)
            .expect("the loaded component rules route loader content")
    );
    let archive = detect_install_candidate_with_rules(
        "anims.vpp_pc",
        SAMPLE_FILE_BYTES,
        None,
        Some(&compatibility),
    )
    .expect("package archive rules detect the archive");
    assert_eq!(archive.target, TargetStrategy::ARCHIVE_FILE);
}

fn component_paths(path: &str) -> BTreeSet<Component>
{
    return detect_install_candidate(path, SAMPLE_FILE_BYTES, None)
        // a panic here is the test's failure signal, and a failed assertion has no caller to recover
        .unwrap_or_else(|| panic!("no candidate detected for {path}"))
        .component_paths;
}

/// The placement strategy the loaded rules route `component` to.
fn routed(component: &Component) -> Option<TargetStrategy>
{
    return crate::settings::component_rules()
        .iter()
        .filter(|rule| return &rule.component == component)
        .find_map(|rule| return rule.strategy.clone());
}
