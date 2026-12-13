/// Fixture values: the detected install candidate is what this names.
const SAMPLE_FILE_BYTES: u64 = 100;
#[cfg(test)]
mod tests
{
    use super::*;


    #[test]
    fn cleo5_script_and_compat_scripts_route_to_cleo()
    {
        for path in cleo5_script_and_compat_scripts_route_to_cleo_cases()
        {
            assert_eq!(
                component_paths(path),
                BTreeSet::from([Component::Cleo]),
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
        assert_eq!(
            cleo.len(),
            1,
            "one CLEO root, not a folder plus a config root"
        );
        assert!(cleo[0].component_paths.contains(&Component::Cleo));
        assert!(
            cleo[0]
                .file_paths
                .iter()
                .any(|path| path.ends_with("Enhance ParticleTXD.ini")),
            "the config belongs to the CLEO root: {:?}",
            cleo[0].file_paths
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
            modules.contains(&Component::CleoModules),
            "cleo_modules file should be a CLEO module, got {modules:?}"
        );
        assert!(!modules.contains(&Component::Cleo));

        let saves = component_paths("cleo/cleo_saves/slot1.sav");
        assert!(
            saves.contains(&Component::CleoSaves),
            "cleo_saves file should be CLEO save data, got {saves:?}"
        );
        assert!(!saves.contains(&Component::Cleo));
    }


    #[test]
    fn cleo_plugin_routes_to_plugin_component_not_script()
    {
        // A .cleo plugin, whether loose or already under cleo_plugins/.
        for path in cleo_plugin_routes_to_plugin_component_not_script_cases()
        {
            let found = component_paths(path);
            assert!(
                found.contains(&Component::CleoPlugin),
                "{path} should be a CLEO plugin, got {found:?}"
            );
            assert!(
                !found.contains(&Component::Cleo),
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
                BTreeSet::from([Component::CleoText]),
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
        assert!(candidate.component_paths.contains(&Component::ModLoaderContent));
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

    fn component_paths(path: &str) -> BTreeSet<Component>
    {
        return detect_install_candidate(path, SAMPLE_FILE_BYTES, None)
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("no candidate detected for {path}"))
            .component_paths;
    }
}

    #[test]
    fn gta_iv_top_level_data_is_not_a_game_tree()
    {
        // SA treats a top-level data/ folder as game content; GTA IV's game
        // trees start with common/pc/update, so Data/ there is tool data.
        assert!(
            detect_install_candidate("Data/bin/ClonksCodingLib.dll", 1, Some(GameAdapterId::GtaIv))
                .is_none(),
            "a top-level Data folder is not a GTA IV game tree"
        );
        assert!(
            detect_install_candidate("Data/bin/ClonksCodingLib.dll", 1, None).is_some(),
            "SA keeps the historical top-level data/ rule"
        );
        let nested = detect_install_candidate(
            "update/common/data/hud.dat",
            1,
            Some(GameAdapterId::GtaIv),
        )
        .expect("a nested game tree still routes");
        assert_eq!(nested.source_root, "update/common");
    }

    #[test]
    fn gta_iv_update_overlay_files_are_copies_not_openiv_steps()
    {
        // Fusion Fix ships its own archives under update/ and its overloader
        // loads them as they are, so they are copies into that tree.
        let iv = Some(GameAdapterId::GtaIv);
        let archive = detect_install_candidate(
            "update/GTAIV.EFLC.FusionFix/IV/GTAIV.FusionFix.img",
            1,
            iv,
        )
        .expect("an archive under update/ is a copy");
        assert_eq!(archive.source_root, "update/GTAIV.EFLC.FusionFix/IV");
        let wrapped = detect_install_candidate("Pack/update/pc/textures/skydome.wtd", 1, iv)
            .expect("a wrapped update/ tree is found at any depth");
        assert_eq!(wrapped.source_root, "Pack/update/pc/textures");
        let direct = detect_install_candidate("update/Console.img", 1, iv)
            .expect("a file directly in update/ is a copy");
        assert_eq!(
            direct.source_root, "update/Console.img",
            "a file directly in update/ is its own source, never the whole overlay"
        );
        assert!(
            detect_install_candidate("update/Fixes/Install.oiv", 1, iv).is_none(),
            "an OpenIV package is still a tool step"
        );
        assert!(
            detect_install_candidate("radar.img", 1, iv).is_none(),
            "an archive outside update/ is still an OpenIV step"
        );
        assert!(
            detect_install_candidate("update/x.img", 1, Some(GameAdapterId::GtaV)).is_none(),
            "GTA V's update/ loads no loose files"
        );
    }

    #[test]
    fn loose_override_detection_is_adapter_scoped()
    {
        // Legacy Saints Row 3 loads these loose; SR2 uses Mods/ and Remastered
        // has no evidence, so the seam stays empty for them.
        assert!(
            detect_install_candidate("Mod/items.xtbl", 1, Some(GameAdapterId::SaintsRow3))
                .is_some()
        );
        assert!(
            detect_install_candidate("Mod/items.xtbl", 1, Some(GameAdapterId::SaintsRow2))
                .is_none()
        );
        assert!(
            detect_install_candidate(
                "Mod/items.xtbl",
                1,
                Some(GameAdapterId::SaintsRow3Remastered)
            )
            .is_none()
        );
        assert!(detect_install_candidate("Mod/items.xtbl", 1, None).is_none());
    }


    #[test]
    fn a_bare_old_folder_is_an_optional_choice_not_default_content()
    {
        assert_eq!(
            detect_option_group("(old)"),
            Some("(old)".to_string()),
            "an old-version folder is a choice"
        );
        assert_eq!(detect_option_group("Old"), Some("Old".to_string()));
        assert_eq!(
            detect_option_group("Old Versions"),
            None,
            "a versioned reference tree stays documentation, not an option"
        );
        assert_eq!(detect_option_group("Old Town Textures"), None);
    }

    #[test]
    fn an_extract_here_wrapper_is_the_payload_not_an_extra()
    {
        // "Extract to GTA SA folder" contains "extra". Read as an extras
        // option, it enclosed every candidate, so the whole mod was skipped
        // as an unselected option and imported with no install roots.
        assert_eq!(detect_option_group("Extract to GTA SA folder/CLEO/foo.cs"), None);
        assert_eq!(detect_option_group("Extracted/modloader/pack/a.dff"), None);
        assert_eq!(
            detect_option_group("Extras/CLEO/foo.cs"),
            Some("Extras".to_string()),
            "an extras folder is still a choice"
        );
        assert_eq!(
            detect_option_group("ExtraFiles/a.dff"),
            Some("ExtraFiles".to_string())
        );
    }

    #[test]
    fn a_translation_container_is_an_optional_choice()
    {
        assert_eq!(
            detect_option_group("(translation)"),
            Some("(translation)".to_string()),
            "language content is a choice, not default content"
        );
        assert_eq!(
            detect_option_group("Tradução"),
            Some("Tradução".to_string())
        );
        assert_eq!(
            detect_option_group("Translation Setup Guide.txt"),
            None,
            "a longer name is ordinary content"
        );
    }

    #[test]
    fn a_parenthesized_quality_variant_is_a_selectable_option()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-paren-variant-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        std::fs::create_dir_all(source.join("Main")).expect("create fixture");
        std::fs::create_dir_all(source.join("(low textures)")).expect("create fixture");
        std::fs::write(source.join("Main").join("x.txd"), b"high").expect("write fixture");
        std::fs::write(source.join("(low textures)").join("x.txd"), b"low")
            .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:\nExtract the folder \"Main\" to your Modloader folder.\n",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option == "(low textures)"),
            "a parenthesized quality variant is a choice: {:?}",
            report.option_groups
        );
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.contains("low textures")),
            "the variant does not overwrite the chosen quality by default: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        let _ = std::fs::remove_dir_all(&root);
    }
