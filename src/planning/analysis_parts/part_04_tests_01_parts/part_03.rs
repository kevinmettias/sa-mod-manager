
    #[test]
    fn negated_placement_is_not_a_copy_instruction()
    {
        let root = test_root("readme_negated_placement");
        let package = root.join("negated.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Extract the files to your GTA SA folder.\n\
                     Can't be installed on ModLoader, as this mod needs to be loaded first.",
                ),
                ("CrashInfo.SA.asi", "asi"),
            ],
        );

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");

        let negated = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.contains("Can't be installed"))
            .expect("the negation line is still captured as a do-not-install note");
        assert_eq!(negated.action, ReadmeAction::DoNotInstall);
        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| instruction.action != ReadmeAction::Copy
                    || !instruction.text.contains("Can't be installed")),
            "a negated placement must never become a copy root"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_infers_missing_cleo_source_from_package_contents()
    {
        let root = test_root("readme_infer_cleo_source");
        let package = root.join("cleo-source.zip");
        write_zip_package(
            &package,
            &[
                ("README.txt", "Copy the files into the CLEO folder."),
                ("scripts/gravityfix.cs", "script"),
                ("scripts/gravityfix.fxt", "text"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        assert_eq!(report.readme_instructions.len(), 1);
        assert_eq!(
            report.readme_instructions[0].source.as_deref(),
            Some("scripts")
        );
        assert_eq!(
            report.readme_instructions[0].target.as_deref(),
            Some("CLEO")
        );
        assert!(report.readme_instructions[0].confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert!(
            report.readme_instructions[0]
                .confidence_reasons
                .iter()
                .any(|reason| reason.contains("package contents"))
        );
        // The instruction names "scripts" as a whole, but the package mixes a
        // CLEO script with CLEO text. Each file keeps its own destination
        // instead of both being copied into one folder.
        assert_eq!(plan.operations.len(), SAMPLE_TWO);
        let script = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("gravityfix.cs"))
            .expect("the CLEO script gets its own operation");
        assert_eq!(script.target_root, root.join("CLEO"));
        let text = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("gravityfix.fxt"))
            .expect("the CLEO text gets its own operation");
        assert_eq!(text.target_root, root.join("CLEO").join("cleo_text"));
        assert!(
            script
                .notes
                .iter()
                .any(|note| note.contains("split install")),
            "the split is explained on the operation"
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_normalizes_weird_formatting_and_fuzzy_root_targets()
    {
        let root = test_root("readme_weird_formatting");
        let package = root.join("root-asi.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "INSTALLATION:\n* DRAG-and-DROP the ASI files -> the folder where gta_sa.exe is.",
                ),
                ("plugin/limit_adjuster.asi", "asi"),
                ("plugin/limit_adjuster.ini", "ini"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        assert_eq!(report.readme_instructions.len(), 1);
        let instruction = &report.readme_instructions[0];
        assert_eq!(instruction.source.as_deref(), Some("plugin"));
        assert_eq!(instruction.target.as_deref(), Some("."));
        assert!(instruction.normalized_text.contains("drag and drop"));
        assert!(instruction.normalized_text.contains("gta sa exe"));
        assert!(instruction.confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "plugin");
        assert_eq!(plan.operations[0].target_root, root);
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

#[test]
    fn an_authors_named_folder_root_outranks_per_file_notes()
    {
        let root = test_root("readme_folder_root");
        let package = root.join("skygfx.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme (or die).txt",
                    "Extract the \"SkyGfx\" folder to the ModLoader folder.\nPlace \"skygfx.asi\" in the game folder.\n",
                ),
                ("SkyGfx/skygfx.asi", "asi"),
                ("SkyGfx/skygfx1.ini", "ini"),
                ("SkyGfx/data/colorcycle.dat", "dat"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let operations: Vec<(&str, &Path)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.as_str(), operation.target_root.as_path()))
            .collect();
        assert_eq!(
            plan.operations.len(),
            1,
            "the author's folder is one root, not one root per file: {operations:?}"
        );
        assert_eq!(plan.operations[0].source_root, "SkyGfx");
        assert_eq!(plan.operations[0].target_kind, TargetKind::ModLoader);
        assert_eq!(
            plan.operations[0].target_root.parent(),
            Some(root.join("modloader").as_path())
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_prefers_the_folder_beside_it_over_a_nested_namesake()
    {
        let candidates = vec![
            "Proper Fixes".to_string(),
            "(optionals)/(optional - Avery)/Proper Fixes".to_string(),
        ];
        assert_eq!(
            super::infer_source_from_line(
                "extract the folder \"proper fixes\" to your modloader folder.",
                &candidates,
                "",
            ),
            Some("Proper Fixes".to_string()),
            "the root readme means the root folder, not an option's namesake"
        );
        assert_eq!(
            super::infer_source_from_line(
                "extract the folder \"proper fixes\" to your modloader folder.",
                &candidates,
                "(optionals)/(optional - Avery)",
            ),
            Some("(optionals)/(optional - Avery)/Proper Fixes".to_string()),
            "a readme inside the option uses the folder beside it"
        );
    }

    #[test]
    fn an_ambiguous_namesake_is_not_guessed_as_a_source()
    {
        let candidates = vec![
            "first/Proper Fixes".to_string(),
            "second/Proper Fixes".to_string(),
        ];
        assert_eq!(
            super::infer_source_from_line(
                "extract the folder \"proper fixes\" to your modloader folder.",
                &candidates,
                "",
            ),
            None,
            "two namesakes and no readme-relative match is left for review"
        );
    }

    #[test]
    fn a_line_that_spells_the_nested_path_still_wins_by_specificity()
    {
        let candidates = vec![
            "Proper Fixes".to_string(),
            "(optionals)/(optional - Avery)/Proper Fixes".to_string(),
        ];
        assert_eq!(
            super::infer_source_from_line(
                "copy (optionals)/(optional - avery)/proper fixes to the modloader folder.",
                &candidates,
                "",
            ),
            Some("(optionals)/(optional - Avery)/Proper Fixes".to_string()),
            "a written-out path selects that folder regardless of the readme"
        );
    }

    #[test]
    fn quoted_and_lossy_folder_names_match_their_candidate()
    {
        assert!(super::has_line_token(super::LineNeedle {
            line: "extract the folder \"models\" to the game folder",
            needle: "models",
        }));
        assert!(super::has_line_token(super::LineNeedle {
            line: "copy the contents the \u{fffd}-main\u{fffd} in your gta san andreas",
            needle: "-main",
        }));
        assert!(super::has_line_token(super::LineNeedle {
            line: "replace (models) now",
            needle: "models",
        }));
    }

    #[test]
    fn the_game_name_names_the_install_folder_but_a_subfolder_does_not()
    {
        let aliases = super::game_name_aliases("GTA IV / EFLC");
        assert_eq!(aliases, vec!["gta iv".to_string(), "eflc".to_string()]);
        assert!(super::has_install_folder_name(
            "copy the contents of data in your gta iv",
            &aliases
        ));
        assert!(
            !super::has_install_folder_name(r"copy the contents of data to gta iv\modloader", &aliases),
            "a path after the game name names a subfolder, not the root"
        );
        assert!(!super::has_install_folder_name("copy the contents to the mods folder", &aliases));
    }

    #[test]
    fn a_readme_placed_folder_replaces_the_loader_mirror()
    {
        let root = test_root("readme_placement");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("enb.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Mod/Installation.txt",
                    "Installation:\nENG:\n-Copy the contents the \"-Main\" in your GTA San Andreas\n",
                ),
                ("Mod/-Main/enbseries.asi", "asi"),
                ("Mod/-Main/enbseries.ini", "[GLOBAL]\nUseEffect=true\n"),
                ("Mod/-Main/d3d9.dll", "proxy"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.source.as_deref().is_some_and(|source| source.ends_with("-Main")))
            .expect("the install sentence names -Main");
        assert_eq!(copy.target.as_deref(), Some("."));
        assert!(
            copy.confidence >= crate::settings::readme_auto_confidence(),
            "the sentence is confident enough to act on: {}",
            copy.confidence
        );
        let placed = report
            .install_candidates
            .iter()
            .find(|candidate| candidate.source_root.ends_with("-Main"))
            .expect("the folder has a candidate");
        assert_eq!(
            placed.target_strategy,
            super::README_PLACEMENT_TARGET_STRATEGY,
            "the loader mirror is replaced by the readme placement"
        );
        assert_eq!(
            placed.file_count, SAMPLE_TWO,
            "the whole folder is one root; the runtime DLL stays out of ordinary copies"
        );
        assert!(
            !placed
                .file_paths
                .iter()
                .any(|path| path.ends_with("d3d9.dll")),
            "loader proxies are runtime content, not ordinary folder files"
        );
        assert!(
            report
                .context_hints
                .iter()
                .any(|hint| hint.contains("loader mirror was dropped"))
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_payload_named_before_the_destination_is_the_source()
    {
        let candidates = vec![
            "to modloader".to_string(),
            "to modloader/GTA VEHICLE SOUNDS".to_string(),
        ];
        assert_eq!(
            super::infer_source_from_line(
                "1 put gta vehicle sounds to modloader folder",
                &candidates,
                "",
            ),
            Some("to modloader/GTA VEHICLE SOUNDS".to_string()),
            "the named folder is the source; the destination wrapper is not"
        );
    }

    #[test]
    fn a_url_is_not_read_as_an_install_destination()
    {
        let normalized = super::normalize_readme_line(
            "Download: https://example.com/modloader-priority-tutorial",
        );
        assert!(
            !normalized.contains("modloader"),
            "URL words are links, not destinations: {normalized}"
        );
        assert!(normalized.contains("download"));
    }

    #[test]
    fn an_advice_line_with_a_tutorial_url_is_not_an_auto_install()
    {
        let root = test_root("readme_advice_url");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("vehicles.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Leiame.txt",
                    "Instruções:\nExtraia a pasta \"Proper Vehicles Retex\" para a pasta do ModLoader.\n\nÉ recomendado diminuir a prioridade desta pasta caso você queira em seguida instalar novos veículos:\nhttps://example.com/modloader-priority-tutorial\n",
                ),
                ("Proper Vehicles Retex/a.txd", "txd"),
                ("ECG - VehicleTXD/b.txd", "txd"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let auto_confidence = crate::settings::readme_auto_confidence();
        let advice = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.text.to_ascii_lowercase().contains("recomendado"))
            .collect::<Vec<_>>();
        assert_eq!(advice.len(), 1, "the advice line is parsed once");
        assert!(
            advice[0].confidence < auto_confidence,
            "advice over a tutorial link is not an auto-install: {}",
            advice[0].confidence
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn change_log_names_are_recognized()
    {
        assert!(super::is_change_log_document("modloader/.data/CHANGELOG.md"));
        assert!(super::is_change_log_document("Release_Notes.txt"));
        assert!(super::is_change_log_document("whats-new.md"));
        assert!(!super::is_change_log_document("Readme.txt"));
        assert!(!super::is_change_log_document("Leia-me.txt"));
    }

    #[test]
    fn a_readme_named_loader_folder_lands_where_its_overlay_does()
    {
        // "Copy the modloader folder from Main" named `Main/modloader`, which
        // holds one mod folder. Detection installs that folder's contents into
        // the package's ModLoader folder, as it does the selected HD option's
        // `modloader/Pack`; the readme's whole `modloader` copy kept the extra
        // `Pack/` level, so the HD car.txd landed beside the main one instead
        // of replacing it, and ModLoader picked between the two. Routed onto
        // the main file, the option must also copy after it.
        let root = test_root("readme_loader_overlay");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("HdOverlay.zip");
        write_zip_package(
            &package,
            &[
                ("Pack/Main/modloader/Pack/car.dff", "main dff"),
                ("Pack/Main/modloader/Pack/car.txd", "main txd"),
                ("Pack/Optional/HD Textures/modloader/Pack/car.txd", "hd txd"),
                (
                    "Pack/readme.txt",
                    "Installation:\nCopy the modloader folder from Main to your game folder.",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: ["Pack/Optional".to_string()].into_iter().collect(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let mut plan = build_install_plan(&report, &options);
        crate::planning::sort_operations_for_apply(&mut plan);
        let copies = [
            "Pack/Main/modloader/Pack/car.txd",
            "Pack/Optional/HD Textures/modloader/Pack/car.txd",
        ];
        let destinations: Vec<PathBuf> = copies
            .iter()
            .filter_map(|file| {
                let operation = plan.operations.iter().find(|operation| {
                    file.to_ascii_lowercase().starts_with(&(operation.source_root.to_ascii_lowercase() + "/"))
                })?;
                let relative = &file[operation.source_root.len() + 1..];
                return Some(operation.target_root.join(relative));
            })
            .collect();
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert_eq!(destinations.len(), copies.len(), "both copies are planned: {sources:?}");
        assert_eq!(destinations[0], destinations[1], "the HD texture replaces the main one: {sources:?}");
        let main = sources.iter().position(|source| source.starts_with("Pack/Main"));
        let option = sources.iter().position(|source| source.starts_with("Pack/Optional"));
        assert!(main < option, "the option copies after the tree it replaces files of: {sources:?}");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
