
    #[test]
    fn a_named_download_file_does_not_borrow_a_package_folder()
    {
        let root = test_root("named_download_file");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("enb.zip");
        write_zip_package(
            &package,
            &[
                (
                    "ENB Files (READ or nothing will work!).txt",
                    "You'll need to download ENB's \"d3d9.dll\" file.\n\nInstallation:\n\n1. Open up the \"Wrapper version\" folder from the downloaded .zip file\n\n2. ONLY move \"d3d9.dll\" from the Wrapper version folder to your GTA IV main folder\n",
                ),
                ("Optionals/readme.ini", "x"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let move_instruction = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.contains("ONLY move"))
            .expect("the move line is read as an instruction");
        assert_eq!(move_instruction.action, ReadmeAction::Copy);
        assert_eq!(
            move_instruction.source, None,
            "a file named from a download must not borrow an unrelated package folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_incompatibility_list_becomes_readme_conflict_evidence()
    {
        let root = test_root("incompatible_mods");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("preset.zip");
        write_zip_package(
            &package,
            &[
                ("d3d9.dll", "dll"),
                (
                    "Incompatible Mods.txt",
                    "These mods are NOT compatible with this preset:\n-DXVK, DxWrapper\n-Latest FusionFix\n-Any other ENB preset\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let conflicts: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.action == ReadmeAction::Conflict)
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            conflicts.iter().any(|text| text.contains("NOT compatible")),
            "the heading is conflict evidence: {conflicts:?}"
        );
        assert!(
            conflicts.iter().any(|text| text.contains("DXVK")),
            "list items inherit the paragraph's incompatibility: {conflicts:?}"
        );
        assert!(
            conflicts.iter().any(|text| text.contains("FusionFix")),
            "every list item is evidence: {conflicts:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_inherited_conflict_quotes_the_rule_not_just_the_label()
    {
        let root = test_root("inherited_conflict");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("options.zip");
        write_zip_package(
            &package,
            &[(
                "readme.txt",
                "Options\n* Nude Mod\nRemoves the pixelation effects so you can see naughty bits. Client side only\n## WARNING Incompatible with German version!\n",
            )],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let conflicts: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.action == ReadmeAction::Conflict)
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            conflicts.iter().any(|text| text.contains("Nude Mod")
                && text.contains("Incompatible with German version")),
            "the inherited entry quotes the author's rule: {conflicts:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_that_rejects_modloader_places_the_payload_in_the_game_tree()
    {
        let root = test_root("modloader_veto");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("veto.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme (or die).txt",
                    "Extract the files to your GTA SA folder (not compatible with ModLoader installation).\n",
                ),
                ("FirstPerson.asi", "asi"),
                ("FirstPerson.ini", "ini"),
                ("data/fonts/fp_font.dat", "dat"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let strategies: Vec<&str> = report
            .install_candidates
            .iter()
            .map(|candidate| candidate.target_strategy.as_str())
            .collect();
        assert!(
            strategies.iter().all(|strategy| !strategy.contains("modloader")),
            "the readme veto removes every loader root: {strategies:?}"
        );
        let whole_package = report
            .install_candidates
            .iter()
            .find(|candidate| candidate.source_root == ".")
            .expect("the payload is one game-tree root");
        assert!(
            whole_package.component_paths.contains(&Component::Asi),
            "the absorbed ASI evidence is kept: {:?}",
            whole_package.component_paths
        );
        assert!(
            !report
                .install_candidates
                .iter()
                .any(|candidate| candidate.source_root == "FirstPerson.asi"),
            "a file already covered by the whole-package root is not planned twice"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn streaming_nodes_files_are_recognized()
    {
        assert!(is_streaming_nodes("modloader/x/nodes0.dat"));
        assert!(is_streaming_nodes("NODES63.DAT"));
        assert!(!is_streaming_nodes("nodes.dat"));
        assert!(!is_streaming_nodes("handling.cfg"));
    }

    #[test]
    fn readme_table_injection_becomes_a_package_risk()
    {
        let root = test_root("readme_injection_risk");
        let package = root.join("carpack.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Paste this handling line:\nINFERNUS 1000.0 5000.0 2.0 0.0 0.3 -0.1 75 0.8 0.9 27.0 200.0 10.0",
                ),
                ("infernus.dff", "model"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .risks
                .iter()
                .any(|r| r.contains("std.data scans .txt")),
            "risks: {:?}",
            report.risks
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_manifest_roots_are_parsed_and_preferred_over_heuristics()
    {
        let root = test_root("wrap_manifest");
        let package = root.join("explicit.wrap");
        write_zip_package(
            &package,
            &[
                (
                    "wrap.json",
                    r#"{
                        "install_roots": [
                            {
                                "source": "files/CLEO",
                                "target": "CLEO",
                                "kind": "cleo",
                                "notes": ["declared by manifest"]
                            }
                        ]
                    }"#,
                ),
                (
                    "README.txt",
                    "Copy the CLEO folder to your game root. Requires CLEO.",
                ),
                ("files/CLEO/gravityfix.cs", "script"),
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

        assert_eq!(report.manifest_roots.len(), 1);
        assert_eq!(report.readme_documents.len(), 1);
        assert!(report.readme_documents[0].text.contains("Requires CLEO"));
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "files/CLEO");
        assert_eq!(plan.operations[0].target_root, root.join("CLEO"));
        assert_eq!(plan.operations[0].notes, vec!["declared by manifest"]);
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_without_manifest_is_rejected()
    {
        let root = test_root("wrap_missing_manifest");
        let package = root.join("missing.wrap");
        write_zip_package(&package, &[("CLEO/gravityfix.cs", "script")]);

        let err = analyze_package_error(&package, &root).to_string();

        assert!(err.contains("must contain wrap.json"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_manifest_validation_reports_bad_roots()
    {
        let root = test_root("wrap_bad_manifest");
        let package = root.join("bad.wrap");
        write_zip_package(
            &package,
            &[(
                "wrap.json",
                r#"{
                    "install_roots": [
                        {
                            "source": "../outside",
                            "target": "CLEO",
                            "kind": "cleo"
                        }
                    ]
                }"#,
            )],
        );

        let err = analyze_package_error(&package, &root).to_string();

        assert!(err.contains("install_roots[0].source"));
        assert!(err.contains("relative package path"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_manifest_validation_requires_existing_source()
    {
        let root = test_root("wrap_missing_source");
        let package = root.join("missing-source.wrap");
        write_zip_package(
            &package,
            &[(
                "wrap.json",
                r#"{
                    "install_roots": [
                        {
                            "source": "files/CLEO",
                            "target": "CLEO",
                            "kind": "cleo"
                        }
                    ]
                }"#,
            )],
        );

        let err = analyze_package_error(&package, &root).to_string();

        assert!(err.contains("source does not exist"));
        assert!(err.contains("files/CLEO"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn messy_readme_copy_instruction_drives_plan_when_confident()
    {
        let root = test_root("readme_instruction");
        let package = root.join("messy.zip");
        write_zip_package(
            &package,
            &[
                (
                    "InstallEN.txt",
                    "Manual install:\n- Transfer the contents of the folder CLEO into your GTA SA directory.",
                ),
                ("CLEO/gravityfix.cs", "script"),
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
        // Inject explicit thresholds so plan inclusion depends only on the code
        // under test, not on the developer's local config file.
        let plan = crate::planning::build::build_install_plan_with(
            &report,
            &options,
            crate::settings::ReadmeThresholds::default(),
        );

        assert_eq!(report.readme_instructions.len(), 1);
        assert_eq!(
            report.readme_instructions[0].source.as_deref(),
            Some("CLEO")
        );
        assert_eq!(
            report.readme_instructions[0].target.as_deref(),
            Some("CLEO")
        );
        assert!(report.readme_instructions[0].confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "CLEO");
        assert_eq!(plan.operations[0].target_root, root.join("CLEO"));
        assert!(plan.operations[0].notes[0].contains("readme evidence"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn vague_readme_instruction_does_not_override_heuristics()
    {
        let root = test_root("vague_readme_instruction");
        let package = root.join("vague.zip");
        write_zip_package(
            &package,
            &[
                ("README.txt", "Install the files as usual."),
                ("CLEO/gravityfix.cs", "script"),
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
        let plan = crate::planning::build::build_install_plan_with(
            &report,
            &options,
            crate::settings::ReadmeThresholds::default(),
        );

        assert_eq!(report.readme_instructions.len(), 1);
        assert!(report.readme_instructions[0].confidence < REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "CLEO");
        assert!(
            !plan.operations[0]
                .notes
                .iter()
                .any(|note| note.contains("readme evidence"))
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn generic_install_guidance_is_not_a_copy_instruction()
    {
        let root = test_root("readme_generic_guidance");
        let package = root.join("generic.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "How to install CLEO mods:\n\
                     The CLEO mods can be installed in the CLEO folder or inside modloader.",
                ),
                ("CLEO/gravityfix.cs", "script"),
            ],
        );

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");

        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| instruction.action != ReadmeAction::Copy),
            "generic how-to prose must not become a placement instruction"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_steps_for_players_without_modloader_are_offered_in_every_readme_language()
    {
        // Portuguese, Spanish and Russian install steps are read, but "without
        // ModLoader" was known only in English. A readme with both methods had
        // its second one applied over the first, as English readmes once did:
        // the folder went into modloader/<mod>/gta3.img, the archive route for
        // players who do not use ModLoader. The Russian heading keeps its
        // Cyrillic capital ("Без"), which ASCII-only lowercasing left alone.
        let root = test_root("without_modloader_languages");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let readmes = [
            (
                "ru.zip",
                "Установка с ModLoader:\n- скопируйте папку \"Better Roads\" в modloader\n\nБез ModLoader:\n- замените файлы в gta3.img\n",
            ),
            (
                "pt.zip",
                "Instalação com ModLoader:\n- coloque a pasta \"Better Roads\" na pasta modloader\n\nInstalação sem ModLoader:\n- substitua os arquivos no gta3.img\n",
            ),
            (
                "es.zip",
                "Instalación con ModLoader:\n- pon la carpeta \"Better Roads\" en modloader\n\nInstalación sin ModLoader:\n- reemplaza los archivos en gta3.img\n",
            ),
        ];
        for (name, readme) in readmes
        {
            let package = root.join(name);
            write_zip_package(
                &package,
                &[("Pack/readme.txt", readme), ("Pack/Better Roads/road.txd", "t"), ("Pack/Better Roads/road.dff", "d")],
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
            let id = name.trim_end_matches(".zip");
            let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();

            assert_eq!(targets, vec![root.join("modloader").join(format!("100_{id}"))], "{name}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
