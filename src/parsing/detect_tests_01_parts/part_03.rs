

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
        for version in a_payload_folder_that_asks_for_a_version_installs_only_the_choice_cases()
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


    /// Cases for `a_payload_folder_that_asks_for_a_version_installs_only_the_choice`, declared apart from the logic that reads them.
    fn a_payload_folder_that_asks_for_a_version_installs_only_the_choice_cases() -> Vec<&'static str>
    {
        return vec!["HD Version", "SD Version"];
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
        for name in a_whole_package_sentence_never_replaces_specific_roots_cases()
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
        for name in a_whole_package_sentence_never_replaces_specific_roots_cases_2()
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




    /// Cases for `a_whole_package_sentence_never_replaces_specific_roots`, declared apart from the logic that reads them.
    fn a_whole_package_sentence_never_replaces_specific_roots_cases() -> Vec<&'static str>
    {
        return vec!["vorbisFile.dll", "vorbisHooked.dll"];
    }

    /// Cases for `a_whole_package_sentence_never_replaces_specific_roots`, declared apart from the logic that reads them.
    fn a_whole_package_sentence_never_replaces_specific_roots_cases_2() -> Vec<&'static str>
    {
        return vec!["vorbisFile.dll", "vorbisHooked.dll"];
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
        for name in a_target_fallback_uses_the_payload_root_not_the_envelope_cases()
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



    /// Cases for `a_target_fallback_uses_the_payload_root_not_the_envelope`, declared apart from the logic that reads them.
    fn a_target_fallback_uses_the_payload_root_not_the_envelope_cases() -> Vec<&'static str>
    {
        return vec!["d3d9.dll", "DFEngine.dll"];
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
        for name in a_conditional_copy_line_offers_optional_content_cases()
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


    /// Cases for `a_conditional_copy_line_offers_optional_content`, declared apart from the logic that reads them.
    fn a_conditional_copy_line_offers_optional_content_cases() -> Vec<&'static str>
    {
        return vec!["ScriptHookV.dll", "dinput8.dll", "NativeTrainer.asi", "PatchFile.dat"];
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
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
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
