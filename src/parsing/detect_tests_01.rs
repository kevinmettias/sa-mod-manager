/// Fixture values: the detected install candidate is what this names.
const SAMPLE_FILE_BYTES: u64 = 100;
#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn cleo5_script_and_compat_scripts_route_to_cleo()
    {
        for path in ["cleo/speedo.cs", "cleo/legacy.cs4", "cleo/older.cs3"]
        {
            assert_eq!(
                component_paths(path),
                BTreeSet::from([Component::Cleo]),
                "{path} should be a CLEO script"
            );
        }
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
        for path in ["cleo/SA.IniFiles.cleo", "cleo/cleo_plugins/SA.Audio.cleo"]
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

    #[test]
    fn text_key_and_cleo_text_folder_route_to_cleo_text()
    {
        for path in [
            "cleo/cleo_text/string_list.fxt",
            "cleo_text/lang.fxt",
            "loose.fxt",
        ]
        {
            assert_eq!(
                component_paths(path),
                BTreeSet::from([Component::CleoText]),
                "{path} should be CLEO text"
            );
        }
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

    #[test]
    fn a_cumulative_install_line_keeps_a_named_data_folder_beside_the_file()
    {
        // Menyoo's readme names a file and a data folder in one cumulative
        // sentence. Both belong in the game folder; the folder keeps its name,
        // and neither name is quoted, so source inference alone drops one.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-cumulative-sources-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("MenyooSP");
        std::fs::create_dir_all(source.join("menyooStuff")).expect("create fixture");
        std::fs::write(source.join("Menyoo.asi"), b"asi").expect("write fixture");
        std::fs::write(source.join("menyooStuff").join("data.xml"), b"<xml/>")
            .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "How to install:\nPlace Menyoo.asi and menyooStuff (and any other important-looking files) in the GTA V directory.\n",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let targets: Vec<(&str, &std::path::Path)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.as_str(), operation.target_root.as_path()))
            .collect();
        assert!(
            targets.contains(&("Menyoo.asi", game.as_path())),
            "the ASI goes to the game root: {targets:?}"
        );
        assert!(
            targets.contains(&("menyooStuff", game.join("menyooStuff").as_path())),
            "the data folder keeps its name under the game root: {targets:?}"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_new_folder_called_name_is_part_of_the_destination()
    {
        // "create a new folder called \"enzo02\"" names the folder the payload
        // belongs in; copying the folder's contents straight into dlcpacks
        // would put dlc.rpf where the game never looks for it.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-called-folder-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("Enzo");
        std::fs::create_dir_all(source.join("enzo02")).expect("create fixture");
        std::fs::write(source.join("enzo02").join("dlc.rpf"), b"dlc").expect("write fixture");
        std::fs::write(
            source.join("readme.txt"),
            "Installation:
1.- Go to \"/update/x64/dlcpacks/\", create a new folder called \"enzo02\" and put inside the \"dlc.rpf\" file.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("go to"))
            .expect("the copy step is parsed");
        assert_eq!(copy.source.as_deref(), Some("enzo02"));
        assert_eq!(copy.target.as_deref(), Some("update/x64/dlcpacks/enzo02"));
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations.iter().any(|operation| operation.source_root == "enzo02"
                && operation.target_root == game.join("update/x64/dlcpacks/enzo02")),
            "the payload keeps its named folder: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn an_arrow_separated_game_path_keeps_the_named_folder()
    {
        // Readmes write game paths with ">" and put the word "folder" before
        // the quoted name. Both must read as one literal destination, and a
        // later path that goes inside update.rpf stays an archive step.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-arrow-path-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("mvisiongt");
        std::fs::create_dir_all(source.join("mvisiongt").join("Add-On")).expect("create fixture");
        std::fs::write(
            source.join("mvisiongt").join("Add-On").join("dlc.rpf"),
            b"dlc",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("mvisiongt").join("Installation.txt"),
            "Installation:

STEP 1

ADD a new folder \"mvisiongt\" to GTA V > mods > update > x64 > dlcpacks and drop the dlc.rpf located in
the download into the folder.

STEP 2

ADD  -    <item>dlcpacks:\\mvisiongt\\</item>
to the end of the dlc list located GTA V > mods > update > update.rpf > common > data

Copy the new dlclist.xml to GTA V > mods > update > update.rpf > common > data
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("add a new folder"))
            .expect("the step is parsed");
        assert_eq!(copy.source.as_deref(), Some("mvisiongt"));
        assert_eq!(
            copy.target.as_deref(),
            Some("mods/update/x64/dlcpacks/mvisiongt")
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
            plan.operations.iter().any(|operation| operation.source_root == "mvisiongt"
                && operation.target_root == game.join("mods/update/x64/dlcpacks/mvisiongt")),
            "the DLC folder lands inside the mods tree: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        let dlc_list = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("dlclist"))
            .expect("the dlc-list copy step is recorded");
        assert!(
            dlc_list.source.is_none() && dlc_list.target.is_none(),
            "a destination inside update.rpf is never a loose copy: {}",
            dlc_list.source.as_deref().unwrap_or("none")
        );
        assert!(
            dlc_list
                .confidence_reasons
                .iter()
                .any(|reason| reason.contains("mods/update/update.rpf")),
            "the review names the archive: {:?}",
            dlc_list.confidence_reasons
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn deletion_guidance_does_not_become_a_copy_destination()
    {
        // "delete all original folders in "Myths Maker/CLEO/Myths" and install
        // only these" is guidance about an installed tree; the same sentence
        // must not replace the ModLoader install with a CLEO copy.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-deletion-guidance-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("mythspack");
        std::fs::create_dir_all(source.join("Myths Maker").join("CLEO").join("Animals"))
            .expect("create fixture");
        std::fs::write(
            source.join("Myths Maker").join("CLEO").join("Animals").join("deer.cs"),
            b"script",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Extract the folder \"Myths Maker\" to your Modloader folder.
You can delete all original folders in \"Myths Maker/CLEO/Myths\" and install only these.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let guidance = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("delete"))
            .expect("the deletion sentence is recorded");
        assert!(
            guidance.confidence < crate::settings::readme_auto_confidence(),
            "deletion guidance stays out of the auto plan: {}",
            guidance.confidence
        );
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let loader = game
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        assert!(
            plan.operations.iter().any(|operation| operation.source_root == "Myths Maker"
                && operation.target_root == loader),
            "the author's ModLoader root stands: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_folder_named_without_its_space_still_resolves()
    {
        // "Extract the folder "WheelDetach" to your Modloader folder." names a
        // package folder written "Wheel Detach"; the compact forms match.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-compact-name-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("wheelpack");
        std::fs::create_dir_all(source.join("Wheel Detach")).expect("create fixture");
        std::fs::write(
            source.join("Wheel Detach").join("WheelDetach.SA.asi"),
            b"asi",
        )
        .expect("write fixture");
        std::fs::write(source.join("Wheel Detach").join("WheelDetach.ini"), b"ini")
            .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Extract the folder \"WheelDetach\" to your Modloader folder.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("wheeldetach"))
            .expect("the folder sentence is parsed");
        assert_eq!(copy.source.as_deref(), Some("Wheel Detach"));
        assert_eq!(copy.target.as_deref(), Some("modloader"));
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let loader = game
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        assert!(
            plan.operations.iter().any(|operation| operation.source_root == "Wheel Detach"
                && operation.target_root == loader),
            "the named folder installs into the loader tree: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_multiplayer_platform_tree_is_a_choice()
    {
        // A story-mode tree beside a "(For SAMP)" multiplayer tree: the
        // platform folder is a selectable option, not a second install.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-platform-choice-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        std::fs::create_dir_all(source.join("modloader").join("Story")).expect("create fixture");
        std::fs::write(source.join("modloader").join("Story").join("story.dat"), b"story")
            .expect("write fixture");
        std::fs::create_dir_all(source.join("(For SAMP)").join("modloader").join("SAMP"))
            .expect("create fixture");
        std::fs::write(
            source.join("(For SAMP)").join("modloader").join("SAMP").join("samp.dat"),
            b"samp",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.eq_ignore_ascii_case("(For SAMP)")),
            "the SAMP tree is an install-mode choice: {:?}",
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
                .all(|operation| !operation.source_root.contains("(For SAMP)")),
            "the multiplayer tree is not installed by default: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root.contains("Story")),
            "the story-mode payload installs: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_payload_with_inner_choices_installs_its_other_content()
    {
        // A payload folder that contains option folders must keep installing its
        // non-option content; the options stay selectable and unselected ones
        // are left out (not skipped with the whole payload).
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-inner-choices-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        for (folder, file, body) in [
            ("Base", "a.dat", "base"),
            ("Choices/Option 1", "a.txt", "one"),
            ("Choices/Option 2", "a.txt", "two"),
        ]
        {
            let dir = source.join("Pack").join(folder);
            std::fs::create_dir_all(&dir).expect("create fixture");
            std::fs::write(dir.join(file), body).expect("write fixture");
        }
        std::fs::write(source.join("Pack").join("tool.asi"), b"asi").expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.ends_with("Option 1")),
            "the inner choices are options: {:?}",
            report.option_groups
        );
        let mut options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let default_plan = crate::prelude::build_install_plan(&report, &options);
        let sources: Vec<&str> = default_plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect();
        assert!(sources.contains(&"Pack/Base"), "base content installs: {sources:?}");
        assert!(sources.contains(&"Pack/tool.asi"), "the ASI installs: {sources:?}");
        assert!(
            default_plan
                .operations
                .iter()
                .all(|operation| !operation.source_root.contains("Choices")),
            "an unchosen option is not installed: {sources:?}"
        );
        options
            .includes
            .insert("Pack/Choices/Option 2".to_string());
        let plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root == "Pack/Choices/Option 2"),
            "the chosen option installs: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_payload_folder_that_asks_for_a_version_installs_only_the_choice()
    {
        // "Choose the version that is best for you, and place the folder
        // \"Pack\" inside modloader" names a choice inside the folder; the
        // default installs neither version and an include picks one.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-nested-choice-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        for version in ["HD Version", "SD Version"]
        {
            let folder = source
                .join("Pack")
                .join("Mobile")
                .join(version);
            std::fs::create_dir_all(&folder).expect("create fixture");
            std::fs::write(folder.join("bottle.txd"), version).expect("write fixture");
        }
        std::fs::write(
            source.join("Readme.txt"),
            "Choose the version that is best for you, and place the folder \"Pack\" inside modloader.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.ends_with("HD Version")),
            "the nested versions stay options: {:?}",
            report.option_groups
        );
        let mut options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let default_plan = crate::prelude::build_install_plan(&report, &options);
        assert!(
            default_plan.operations.is_empty(),
            "the unchosen payload is not installed: {:?}",
            default_plan
                .operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        options
            .includes
            .insert("Pack/Mobile/HD Version".to_string());
        let plan = crate::prelude::build_install_plan(&report, &options);
        let loader = game
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        assert!(
            plan.operations.iter().any(|operation| operation.source_root
                == "Pack/Mobile/HD Version"
                && operation.target_root == loader),
            "the chosen version installs into the loader tree: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_copy_of_a_loader_container_installs_its_named_folder()
    {
        // Readme: copy the contents of "To copy to game folder" into the game
        // folder. The contents are a literal modloader/<name>/ tree; the named
        // folder is the payload, not a second modloader level.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-loader-container-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("pack");
        std::fs::create_dir_all(
            source
                .join("Pack")
                .join("To copy to game folder")
                .join("modloader")
                .join("Prop Vehicles"),
        )
        .expect("create fixture");
        std::fs::write(
            source
                .join("Pack")
                .join("To copy to game folder")
                .join("modloader")
                .join("Prop Vehicles")
                .join("x.txd"),
            b"tex",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Copy the contents of the folder \"To copy to game folder\" into the game folder.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let loader = game
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        let sources: Vec<&str> = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect();
        assert!(
            sources.iter().any(|source| source
                .to_ascii_lowercase()
                .ends_with("to copy to game folder/modloader/prop vehicles")),
            "the named loader folder is the source: {sources:?}"
        );
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.target_root == loader),
            "the payload installs into the package loader folder: {sources:?}"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_whole_package_sentence_never_replaces_specific_roots()
    {
        // "place both DLL files into the game directory" resolves to the whole
        // package; it must not absorb the two per-file roots the layout gives.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-whole-package-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("loader");
        std::fs::create_dir_all(&source).expect("create fixture");
        for name in ["vorbisFile.dll", "vorbisHooked.dll"]
        {
            std::fs::write(source.join(name), b"dll").expect("write fixture");
        }
        std::fs::write(
            source.join("ReadMe.txt"),
            "INSTALLATION: place both DLL provided files into game directory, overwriting the old files.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let sources: Vec<&str> = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect();
        assert!(
            !sources.contains(&"."),
            "the whole package is not an install root here: {sources:?}"
        );
        for name in ["vorbisFile.dll", "vorbisHooked.dll"]
        {
            assert!(
                plan.operations
                    .iter()
                    .any(|operation| operation.source_root == name
                        && operation.target_root == game),
                "{name} keeps its own root: {sources:?}"
            );
        }
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_target_fallback_uses_the_payload_root_not_the_envelope()
    {
        // A readme says "copy everything inside GameFiles" and later has
        // target-only lines ("create the install folder ..."). The fallback
        // source must be the payload's common root, never the envelope that
        // also holds docs and installers.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-payload-root-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("SR2_pc.exe"), b"exe").expect("write fixture");
        let source = root.join("Pack");
        std::fs::create_dir_all(source.join("ModPack").join("GameFiles")).expect("create fixture");
        for name in ["d3d9.dll", "DFEngine.dll"]
        {
            std::fs::write(source.join("ModPack").join("GameFiles").join(name), b"dll")
                .expect("write fixture");
        }
        std::fs::write(source.join("ModPack").join("Install.bat"), b"bat").expect("write fixture");
        std::fs::write(
            source.join("ModPack").join("README.txt"),
            "Copy everything inside GameFiles\\ into \\steamapps\\common\\Saints Row 2\\
1. Install Saints Row 2 in Steam
create the install folder, settings, and save folders.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let sources: Vec<&str> = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect();
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root == "ModPack/GameFiles"
                    && operation.target_root == game),
            "the payload root is planned: {sources:?}"
        );
        assert!(
            !sources.contains(&"ModPack"),
            "the envelope is never the install root: {sources:?}"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_conditional_copy_line_offers_optional_content()
    {
        // "If you need a trainer then copy NativeTrainer.asi as well" offers an
        // optional file; it is not a missing dependency. Support prose with no
        // copy verb stays out of the optional path.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-conditional-copy-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("ScriptHookV");
        std::fs::create_dir_all(source.join("bin")).expect("create fixture");
        for name in ["ScriptHookV.dll", "dinput8.dll", "NativeTrainer.asi", "PatchFile.dat"]
        {
            std::fs::write(source.join("bin").join(name), b"file").expect("write fixture");
        }
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:
1. Copy ScriptHookV.dll to the game's main folder.
2. If you need a trainer then copy NativeTrainer.asi as well.
3. If you need help, message me on twitter.
4. If you are having this problem, copy PatchFile.dat to the game folder.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let trainer = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("trainer"))
            .expect("the conditional line is recorded");
        assert_eq!(trainer.action, crate::prelude::ReadmeAction::ConditionalCopy);
        assert!(
            trainer
                .source
                .as_deref()
                .is_some_and(|source| source.ends_with("NativeTrainer.asi")),
            "the optional file is the source: {:?}",
            trainer.source
        );
        assert!(
            report.readme_instructions.iter().all(|instruction| {
                !instruction.text.to_ascii_lowercase().contains("need help")
                    || instruction.action == crate::prelude::ReadmeAction::Requires
            }),
            "support prose is not optional install content"
        );
        let symptom = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("having this problem"))
            .expect("the symptom-gated line is recorded");
        assert_eq!(symptom.action, crate::prelude::ReadmeAction::ConditionalCopy);
        assert!(
            symptom
                .source
                .as_deref()
                .is_some_and(|source| source.ends_with("PatchFile.dat")),
            "the conditional patch is the optional source: {:?}",
            symptom.source
        );
        assert!(
            report
                .conditional_sources
                .iter()
                .any(|source| source.ends_with("PatchFile.dat")),
            "the conditional source is offered to the profile: {:?}",
            report.conditional_sources
        );
        let default_options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let default_plan = crate::prelude::build_install_plan(&report, &default_options);
        assert!(
            default_plan
                .operations
                .iter()
                .all(|operation| !operation.source_root.ends_with("PatchFile.dat")),
            "a conditional copy is never installed by default: {:?}",
            default_plan
                .operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        let mut included = default_options.clone();
        included
            .includes
            .insert("bin/PatchFile.dat".to_string());
        let opt_in = crate::prelude::build_install_plan(&report, &included);
        let patch = opt_in
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("PatchFile.dat"))
            .expect("including the source installs the conditional copy");
        assert_eq!(patch.target_root, game);
        assert!(patch.optional, "the included conditional root stays optional");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_refined_root_keeps_its_runtime_file_visible_for_bootstrap()
    {
        // The readme names one DLL inside bin/; refining the coarse bin root
        // away must not hide the ASI loader from bootstrap-plan, which only
        // scans install roots.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-runtime-rescue-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTA5.exe"), b"exe").expect("write fixture");
        let source = root.join("ScriptHookV");
        std::fs::create_dir_all(source.join("bin")).expect("create fixture");
        std::fs::write(source.join("bin").join("ScriptHookV.dll"), b"hook").expect("write fixture");
        std::fs::write(source.join("bin").join("dinput8.dll"), b"loader").expect("write fixture");
        std::fs::write(source.join("bin").join("NativeTrainer.asi"), b"trainer")
            .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:
1. Copy ScriptHookV.dll to the game's main folder, i.e. where GTA5.exe is located.
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let hook = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("ScriptHookV.dll"))
            .expect("the readme's DLL is planned");
        assert_ne!(hook.target_kind, crate::prelude::TargetKind::Bootstrap);
        assert_eq!(hook.target_root, game);
        let loader = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("dinput8.dll"))
            .unwrap_or_else(|| {
                panic!(
                    "the ASI loader stays visible after the coarse root is refined: {:?}",
                    plan.operations
                        .iter()
                        .map(|operation| (&operation.source_root, &operation.target_kind))
                        .collect::<Vec<_>>()
                )
            });
        assert_eq!(loader.target_kind, crate::prelude::TargetKind::Bootstrap);
        assert_eq!(loader.target_root, game);
        assert!(
            plan.operations
                .iter()
                .all(|operation| operation.source_root != "bin"),
            "the coarse root is refined away"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_navigate_to_folder_completes_the_next_drop_line()
    {
        // A step header names the folder once ("Navigate to \common\data");
        // the following line says only "into the folder". The header's folder
        // is the destination, and the files the refined root leaves out of the
        // plan stay visible as manual steps.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-step-folder-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        let source = root.join("SupremacyArms");
        std::fs::create_dir_all(source.join("Files").join("Weapon Specs")).expect("create fixture");
        std::fs::create_dir_all(source.join("Files").join("Models").join("weapons.img"))
            .expect("create fixture");
        std::fs::write(
            source.join("Files").join("Weapon Specs").join("WeaponInfo.xml"),
            b"<xml/>",
        )
        .expect("write fixture");
        std::fs::write(
            source
                .join("Files")
                .join("Models")
                .join("weapons.img")
                .join("w_pumpshot.wdr"),
            b"model",
        )
        .expect("write fixture");
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:
Navigate to \\common\\data
Drag & drop contents of the Weapon Specs folder into the folder
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("weapon specs folder"))
            .expect("the drop line is parsed");
        assert_eq!(copy.source.as_deref(), Some("Files/Weapon Specs"));
        assert_eq!(copy.target.as_deref(), Some("common/data"));
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let operation = plan
            .operations
            .iter()
            .find(|operation| operation.source_root == "Files/Weapon Specs")
            .expect("the readme root is planned");
        assert_eq!(operation.target_root, game.join("common/data"));
        let recovered = crate::prelude::recovered_manual_payloads(
            &report,
            &report.manual_payloads,
            &plan,
        );
        let model = recovered
            .iter()
            .find(|payload| payload.path.ends_with("w_pumpshot.wdr"))
            .expect("the model the refined root left out is not dropped");
        assert_eq!(model.tool, "OpenIV");
        assert!(
            recovered
                .iter()
                .all(|payload| !payload.path.ends_with("WeaponInfo.xml")),
            "the planned file is not also a manual step"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn an_opened_archive_is_the_destination_of_the_next_drag_line()
    {
        // The header opens the archive and says where it lives; the drag line
        // says only "into the archive". The files belong to that archive, even
        // when their names carry no extension the extension rules know.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-step-archive-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        let source = root.join("SupremacyArms");
        std::fs::create_dir_all(source.join("Sounds")).expect("create fixture");
        for name in ["WEAPONS", "EXPLOSIONS"]
        {
            std::fs::write(source.join("Sounds").join(name), b"audio").expect("write fixture");
        }
        std::fs::write(
            source.join("Readme.txt"),
            "Installation:
Open resident.rpf located in \\pc\\audio\\Sfx
Enable Edit mode
Drag & drop contents of the Sounds folder into the archive
",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        for name in ["WEAPONS", "EXPLOSIONS"]
        {
            let payload = report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(name))
                .unwrap_or_else(|| panic!("{name} is a manual payload"));
            assert_eq!(payload.tool, "OpenIV");
            assert!(
                payload.reason.contains("pc/audio/Sfx/resident.rpf"),
                "the step header's archive is the destination: {}",
                payload.reason
            );
            assert!(
                payload
                    .readme_evidence
                    .as_deref()
                    .is_some_and(|evidence| evidence.contains("Drag & drop")),
                "the drag line is the evidence: {:?}",
                payload.readme_evidence
            );
        }
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_folder_sent_into_an_archive_is_a_manual_payload_not_a_folder_copy()
    {
        // The readme says to move a folder's files into a container archive
        // (`pc/anim/anim.img`). That is an OpenIV insertion, not a copy to a
        // folder named after the archive, and no loose copy may be planned.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-archive-destination-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("game");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("GTAIV.exe"), b"exe").expect("write fixture");
        let source = root.join("Rivers");
        std::fs::create_dir_all(source.join("anims")).expect("create fixture");
        for wad in ["melee_player_ground.wad", "move_injured_lower.wad"]
        {
            std::fs::write(source.join("anims").join(wad), b"wad").expect("write fixture");
        }
        std::fs::write(
            source.join("Readme.txt"),
            "Instalation:\nFor GTA 4: Transfer files from anims folder: GTAIV // pc // anim // anim.img\n",
        )
        .expect("write fixture");
        let report = crate::prelude::analyze_package(&source, &game).expect("analyze fixture");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("transfer files"))
            .expect("the archive line is recorded");
        assert!(
            copy.source.is_none() && copy.target.is_none(),
            "an archive destination is never a loose folder copy: {}",
            copy.source.as_deref().unwrap_or("none")
        );
        assert!(
            copy.confidence_reasons
                .iter()
                .any(|reason| reason.contains("pc/anim/anim.img")),
            "the review names the archive it belongs in: {:?}",
            copy.confidence_reasons
        );
        for wad in ["melee_player_ground.wad", "move_injured_lower.wad"]
        {
            let payload = report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(wad))
                .unwrap_or_else(|| panic!("{wad} is a manual payload"));
            assert_eq!(payload.tool, "OpenIV");
            assert!(
                payload
                    .readme_evidence
                    .as_deref()
                    .is_some_and(|evidence| evidence.contains("anim.img")),
                "the evidence line names the destination archive: {:?}",
                payload.readme_evidence
            );
        }
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
