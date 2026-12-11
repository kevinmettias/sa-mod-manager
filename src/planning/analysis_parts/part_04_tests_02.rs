
    #[test]
    fn declared_metadata_is_read_from_the_package()
    {
        let root = test_root("package_metadata");
        let package = root.join("metadata.zip");
        write_zip_package(
            &package,
            &[
                (
                    "fabric.mod.json",
                    r#"{"id":"examplemod","name":"Example","version":"1.2.3",
                        "depends":{"fabric-api":"*"},"breaks":{"badmod":"*"}}"#,
                ),
                ("example/data.txt", "payload"),
            ],
        );

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(report.package_metadata.len(), 1);
        let metadata = &report.package_metadata[0];
        assert_eq!(metadata.id.as_deref(), Some("examplemod"));
        assert_eq!(metadata.version.as_deref(), Some("1.2.3"));
        assert!(
            metadata
                .dependencies
                .iter()
                .any(|dependency| dependency.id == "fabric-api" && dependency.kind == "requires")
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn uncovered_archive_assets_are_reported_as_manual_payloads()
    {
        let root = test_root("manual_payloads");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("img.zip");
        write_zip_package(
            &package,
            &[
                ("radar.img", "img"),
                ("plugins/NoCursorEscape.asi", "asi"),
                ("README.txt", "Drop the img into the game."),
            ],
        );

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");

        assert_eq!(report.manual_payloads.len(), 1);
        assert_eq!(report.manual_payloads[0].path, "radar.img");
        assert_eq!(report.manual_payloads[0].tool, "OpenIV");
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn folders_shipping_the_same_file_names_are_alternatives()
    {
        let roots = BTreeMap::from([
            (
                "a".to_string(),
                shared_candidate("Main Files/common", &["handling.cfg"]),
            ),
            (
                "b".to_string(),
                shared_candidate("Minimal Edition/common", &["handling.cfg"]),
            ),
            (
                "c".to_string(),
                shared_candidate("IV/common", &["handling.cfg"]),
            ),
        ]);

        let mut state = EntryClassificationState::default();
        super::mark_shared_payload_options(&roots, &["iv"], &mut state);

        assert!(state.option_roots.contains("Main Files/common"));
        // A candidate inside a marked family folder is represented by the
        // family folder itself, so one include covers its whole tree.
        assert!(state.option_roots.contains("Minimal Edition"));
        assert!(
            !state.option_roots.contains("IV/common"),
            "adapter variant folders are cumulative, not alternatives"
        );
        assert!(
            state
                .context_hints
                .iter()
                .any(|hint| hint.contains("alternatives"))
        );
    }

    fn shared_candidate(source: &str, files: &[&str]) -> InstallCandidate
    {
        return InstallCandidate {
            source_root: source.to_string(),
            target_strategy: "modloader/<mod>".to_string(),
            file_count: files.len(),
            total_bytes: 1,
            component_paths: BTreeSet::new(),
            notes: BTreeSet::new(),
            file_paths: files
                .iter()
                .map(|file| format!("{source}/{file}"))
                .collect(),
        };
    }

    #[test]
    fn a_file_name_subset_is_an_overlay_unless_it_names_an_edition()
    {
        let overlay = BTreeMap::from([
            (
                "main".to_string(),
                shared_candidate("Storyline Improvement", &["a.txd", "b.txd", "c.txd"]),
            ),
            (
                "bonus".to_string(),
                shared_candidate(".Bonus/Upscaled", &["a.txd", "b.txd"]),
            ),
        ]);
        let mut state = EntryClassificationState::default();
        super::mark_shared_payload_options(&overlay, &[], &mut state);
        assert!(!state.option_roots.contains(".Bonus"));
        let editions = BTreeMap::from([
            (
                "main".to_string(),
                shared_candidate("Main Files/common", &["a.txd", "b.txd", "c.txd"]),
            ),
            (
                "edition".to_string(),
                shared_candidate("Minimal Edition/common", &["a.txd"]),
            ),
        ]);
        let mut edition = EntryClassificationState::default();
        super::mark_shared_payload_options(&editions, &[], &mut edition);
        assert!(
            edition.option_roots.contains("Minimal Edition"),
            "a reduced edition is an alternative, not an overlay"
        );
    }

    #[test]
    fn sibling_resolution_folders_are_mutually_exclusive_options()
    {
        let root = test_root("variant_resolution_folders");
        let package = root.join("variants.zip");
        write_zip_package(
            &package,
            &[
                ("720p/My Mod/data/fonts.dat", "small"),
                ("1080p/My Mod/data/fonts.dat", "large"),
            ],
        );

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(report.option_groups.contains(&"720p".to_string()));
        assert!(report.option_groups.contains(&"1080p".to_string()));
        assert!(
            report
                .context_hints
                .iter()
                .any(|hint| hint.contains("mutually exclusive variant folders"))
        );

        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations.is_empty(),
            "a choice between variants must not install every variant"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn sibling_runtime_versions_are_one_family_but_unrelated_folders_are_not()
    {
        assert_eq!(
            variant_family_key("AsiVersion"),
            variant_family_key("WrapperVersion")
        );
        assert_eq!(
            variant_family_key("Loadscreens 2K Definitive"),
            variant_family_key("Loadscreens 4K Definitive")
        );
        assert!(variant_family_key("models").is_none());
        assert!(variant_family_key("Proper Fixes").is_none());
    }

    #[test]
    fn goal_and_quantity_tiers_are_one_family()
    {
        let less = variant_family_key("For Less Mods");
        let more = variant_family_key("For More Mods");
        assert_eq!(less, more);
        let low_quantity = variant_family_key("0,1x traffic");
        let high_quantity = variant_family_key("5x traffic 5x peds");
        assert_eq!(low_quantity, high_quantity);
        assert_eq!(low_quantity, variant_family_key("Stock Traffic (Means Gta base)"));
        let default_density = variant_family_key("Default Trash Density");
        assert_eq!(default_density, variant_family_key("More Trash Density"));
        assert_eq!(default_density, variant_family_key("Remove All Trash"));
    }

    #[test]
    fn manual_install_and_tool_installer_are_one_delivery_choice()
    {
        let manual = variant_family_key("Manual install");
        assert_eq!(manual, variant_family_key("OIV installer"));
        assert_eq!(manual, Some("kind:install-mode".to_string()));
        assert!(variant_family_key("Screenshots").is_none());
    }

    #[test]
    fn readme_prose_install_options_become_option_folders()
    {
        let root = test_root("readme_install_options");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("lights.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "File contains two main different install options, HPS (4139 lights) and LED (4421 lights).\n",
                ),
                ("Set/HPS Lights/a.dat", "hps"),
                ("Set/LED Lights/b.dat", "led"),
                ("Other/Alpha/x.dat", "alpha"),
                ("Other/Beta/y.dat", "beta"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(report.option_groups.iter().any(|option| option == "Set/HPS Lights"));
        assert!(report.option_groups.iter().any(|option| option == "Set/LED Lights"));
        assert!(!report.option_groups.iter().any(|option| option == "Other/Alpha"));
        assert!(!report.option_groups.iter().any(|option| option == "Other/Beta"));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_fuses_multiline_install_paragraph_context()
    {
        let root = test_root("readme_multiline_context");
        let package = root.join("multiline.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Installation:\nCopy the files.\nDestination: CLEO folder.",
                ),
                ("scripts/gravityfix.cs", "script"),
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
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| matches!(instruction.action, ReadmeAction::Copy))
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(copy.source.as_deref(), Some("scripts"));
        assert_eq!(copy.target.as_deref(), Some("CLEO"));
        assert!(copy.normalized_text.contains("destination cleo folder"));
        assert!(copy.confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "scripts");
        assert_eq!(plan.operations[0].target_root, root.join("CLEO"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_maps_loose_model_files_to_modloader_gta3_img()
    {
        let root = test_root("readme_loose_models");
        let package = root.join("vehicle.zip");
        write_zip_package(
            &package,
            &[
                ("README.txt", "Copy the files into gta3.img."),
                ("models/infernus.dff", "model"),
                ("models/infernus.txd", "texture"),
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
        assert_eq!(instruction.source.as_deref(), Some("models"));
        // The analysis names the mod's own gta3.img; the plan resolves it to
        // the mod's ModLoader folder (the one every other root of it uses).
        assert_eq!(
            instruction.target.as_deref(),
            Some(crate::planning::PACKAGE_GTA3_IMG_TARGET)
        );
        assert!(instruction.confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "models");
        assert_eq!(
            plan.operations[0].target_root,
            root.join("modloader")
                .join(crate::settings::modloader_folder_name(&plan.package_id))
                .join("gta3.img")
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_gta3_img_copy_lands_in_the_mods_own_loader_folder()
    {
        // The target was fixed at analysis time from the analysed path's
        // name. Re-analysing the library copy (an option change, a nested
        // archive) names it `source`, so every such mod shared one
        // modloader/source/gta3.img, apart from its own ModLoader folder.
        let root = test_root("readme_gta3_library_copy");
        let package = root.join("source");
        fs::create_dir_all(package.join("models")).expect("create fixture");
        fs::write(package.join("README.txt"), "Copy the files into gta3.img.").expect("write fixture");
        fs::write(package.join("models").join("infernus.dff"), b"model").expect("write fixture");
        fs::write(package.join("models").join("infernus.txd"), b"texture").expect("write fixture");
        let report = analyze_package(&package, &root).expect("analyze");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        let plan = build_install_plan_with_id(&report, &options, Some("vehicle"));

        let loader = root
            .join("modloader")
            .join(crate::settings::modloader_folder_name("vehicle"));
        assert_eq!(plan.operations.len(), 1, "{:#?}", describe(&plan));
        assert_eq!(plan.operations[0].target_root, loader.join("gta3.img"));
        remove_directory_if_exists(&root).expect("remove fixture");
    }

    #[test]
    fn deep_analysis_reports_nested_archive_shape()
    {
        let root = test_root("deep_nested_shape");
        let inner = root.join("inner.zip");
        write_zip_package(&inner, &[("CLEO/nested.cs", "script")]);
        let inner_bytes = fs::read(&inner).expect("the test fixture is created before this assertion reads it");
        let outer = root.join("outer.zip");
        write_zip_package_bytes(&outer, &[("mods/inner.zip", &inner_bytes)]);

        let shallow = analyze_package(&outer, &root).expect("the test fixture is created before this assertion reads it");
        assert!(shallow.nested.is_empty());

        let deep = analyze_package_with_options(
            &outer,
            &root,
            AnalyzeOptions {
                deep: true,
            },
        )
        .expect("the test fixture is created before this assertion reads it");
        assert_eq!(deep.nested.len(), 1);
        assert_eq!(deep.nested[0].path, "mods/inner.zip");
        assert_eq!(deep.nested[0].depth, 1);
        assert_eq!(deep.nested[0].shape, PackageShape::CleoPackage);
        assert_eq!(deep.nested[0].entry_count, 1);
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn deep_analysis_stops_at_the_depth_cap()
    {
        let root = test_root("deep_depth_cap");
        let payload_zip = root.join("leaf.zip");
        write_zip_package(&payload_zip, &[("CLEO/leaf.cs", "script")]);
        let mut payload = fs::read(&payload_zip).expect("the test fixture is created before this assertion reads it");
        for level in 0..5
        {
            let wrapper = root.join(format!("layer-{level}.zip"));
            let name = format!("layer-{level}.zip");
            write_zip_package_bytes(&wrapper, &[(name.as_str(), &payload)]);
            payload = fs::read(&wrapper).expect("the test fixture is created before this assertion reads it");
        }
        let outer = root.join("deepest.zip");
        fs::write(&outer, &payload).expect("the test fixture is created before this assertion reads it");

        let report = analyze_package_with_options(
            &outer,
            &root,
            AnalyzeOptions {
                deep: true,
            },
        )
        .expect("the test fixture is created before this assertion reads it");
        // Layers 1..=3 are inspected; the fourth is past the cap.
        assert_eq!(report.nested.len(), super::DEEP_INSPECT_MAX_DEPTH);
        assert!(report.nested.iter().all(|info| info.depth <= super::DEEP_INSPECT_MAX_DEPTH));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn detected_option_sources_lists_optional_folders()
    {
        let root = test_root("detected_options");
        let package = root.join("options");
        fs::create_dir_all(package.join("Optional").join("Extra"))
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(package.join("data"))
            .expect("the test fixture is created before this assertion reads it");
        fs::write(package.join("Optional").join("Extra").join("x.txd"), "texture")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(package.join("data").join("handling.cfg"), "handling")
            .expect("the test fixture is created before this assertion reads it");
        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        assert!(report.option_groups.iter().any(|option| option.to_ascii_lowercase().contains("optional")));
        let sources = detected_option_sources(&report);
        assert!(sources.iter().any(|source| source.to_ascii_lowercase().contains("optional")));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    fn analyze_package_error(package: &Path, root: &Path) -> AppError
    {
        return analyze_package(package, root)
            .map(|_| ())
            .expect_err("test package should fail analysis");
    }

    fn write_zip_package(path: &Path, entries: &[(&str, &str)])
    {
        let file = fs::File::create(path).expect("the test fixture is created before this assertion reads it"); // error-type: allow included only from cfg(test) harness code
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for (name, text) in entries
        {
            zip.start_file(*name, options).expect("the test fixture is created before this assertion reads it"); // error-type: allow included only from cfg(test) harness code
            zip.write_all(text.as_bytes()).expect("the test fixture is created before this assertion reads it"); // error-type: allow included only from cfg(test) harness code
        }
        zip.finish().expect("the test fixture is created before this assertion reads it"); // error-type: allow included only from cfg(test) harness code
    }

    fn write_zip_package_bytes(path: &Path, entries: &[(&str, &[u8])])
    {
        let file = fs::File::create(path).expect("the test fixture is created before this assertion reads it"); // error-type: allow included only from cfg(test) harness code
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for (name, bytes) in entries
        {
            zip.start_file(*name, options).expect("the test fixture is created before this assertion reads it"); // error-type: allow included only from cfg(test) harness code
            zip.write_all(bytes).expect("the test fixture is created before this assertion reads it"); // error-type: allow included only from cfg(test) harness code
        }
        zip.finish().expect("the test fixture is created before this assertion reads it"); // error-type: allow included only from cfg(test) harness code
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it"); // error-type: allow included only from cfg(test) harness code
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it"); // error-type: allow included only from cfg(test) harness code
        return root;
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }

    #[test]
    fn add_on_and_replace_choices_are_mutually_exclusive_options()
    {
        let root = test_root("addon_replace_options");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("car.zip");
        write_zip_package(
            &package,
            &[
                ("[Add-On]/update/x64/dlcpacks/bc/dlc.rpf", "archive"),
                ("[Add-On]/Readme.txt", "notes"),
                ("[Replace]/osiris.yft", "model"),
                ("[Replace]/ENG Readme.txt", "notes"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.contains("Add-On")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.contains("Replace")),
            "options: {options:?}"
        );
        let archive = report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with("bc/dlc.rpf"))
            .expect("the add-on archive is a manual payload");
        assert!(archive.reason.contains("dlclist.xml"));
        // Documentation inside a choice folder is not a payload.
        assert!(
            !report
                .manual_payloads
                .iter()
                .any(|payload| payload.path.to_ascii_lowercase().ends_with("readme.txt"))
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrapped_add_on_and_replace_folders_are_options()
    {
        let root = test_root("wrapped_addon_options");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("wrapped-car.zip");
        write_zip_package(
            &package,
            &[
                ("2017 Ford GT/ADD-ON/Files/dlc.rpf", "archive"),
                ("2017 Ford GT/REPLACE/Files/bullet.yft", "model"),
                ("2017 Ford GT/TEMPLATE/template.jpg", "image"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("ADD-ON")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.ends_with("REPLACE")),
            "options: {options:?}"
        );
        // The image in TEMPLATE is documentation, not a payload.
        assert!(
            !report
                .manual_payloads
                .iter()
                .any(|payload| payload.path.to_ascii_lowercase().ends_with(".jpg"))
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_lines_describing_payloads_are_attached_as_evidence()
    {
        let root = test_root("payload_evidence");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("sound-pack.zip");
        write_zip_package(
            &package,
            &[
                ("RSE5.3_StandardFull.oiv", "archive"),
                ("Fivem Files/RESIDENT.rpf", "archive"),
                ("Other Files/thing.dat", "data"),
                (
                    "Readme.txt",
                    "RSE5.3_StandardFull.oiv => Full Mod\n\
                     Fivem Files Folder => Files necessary for operation in Fivem\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let evidence = |suffix: &str| {
            report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(suffix))
                .unwrap_or_else(|| panic!("payload {suffix} is listed"))
                .readme_evidence
                .clone()
        };
        let full_mod = evidence("RSE5.3_StandardFull.oiv").expect("the oiv has evidence");
        assert!(full_mod.contains("Full Mod"), "evidence: {full_mod}");
        let fivem = evidence("RESIDENT.rpf").expect("the folder description applies");
        assert!(fivem.contains("Fivem"), "evidence: {fivem}");
        assert!(
            evidence("thing.dat").is_none(),
            "an undescribed payload gets no evidence"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn single_player_and_fivem_folders_are_options()
    {
        let root = test_root("installation_modes");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("modes-car.zip");
        write_zip_package(
            &package,
            &[
                ("765ltv2/FiveM/765lt/stream/765lt.yft", "model"),
                ("765ltv2/SP - OIV/765lt.oiv", "archive"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("FiveM")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.ends_with("SP - OIV")),
            "options: {options:?}"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_tables_describing_payload_choices_become_insights()
    {
        let root = test_root("readme_choice");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("choice.zip");
        write_zip_package(
            &package,
            &[
                ("RSE5.3_StandardFull.oiv", "archive"),
                ("RSE5.3_OnlySound_NoMeta.oiv", "archive"),
                (
                    "Readme.txt",
                    "RSE5.3_StandardFull.oiv => Full Mod\n\
                     RSE5.3_OnlySound_NoMeta.oiv => Only Sound Version (no meta files edit)\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let insight = report
            .readme_insights
            .iter()
            .find(|insight| insight.rule_id == "readme.choice-table")
            .expect("the described choice is an insight");
        assert!(insight.detail.contains("StandardFull"));
        assert!(insight.detail.contains("OnlySound"));
        assert_eq!(insight.source_readme, "Readme.txt");

        // Two described files without choice wording are a table, not a choice.
        let plain = root.join("plain.zip");
        write_zip_package(
            &plain,
            &[
                ("a.dat", "x"),
                ("b.dat", "y"),
                ("Readme.txt", "a.dat => first data file\nb.dat => second data file\n"),
            ],
        );
        let report = analyze_package(&plain, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            !report
                .readme_insights
                .iter()
                .any(|insight| insight.rule_id == "readme.choice-table")
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_config_beside_its_plugin_follows_it()
    {
        let root = test_root("plugin_config_sibling");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("zlp.zip");
        write_zip_package(
            &package,
            &[
                ("ZolikaPatch.asi", "plugin"),
                ("ZolikaPatch.ini", "[Options]"),
                ("ZolikaPatch.toml", "Option = true"),
                ("unrelated.ini", "[Other]"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        for config in ["ZolikaPatch.ini", "ZolikaPatch.toml"]
        {
            assert!(
                report
                    .install_candidates
                    .iter()
                    .any(|candidate| candidate
                        .file_paths
                        .iter()
                        .any(|path| path == config)),
                "{config} is part of the plan"
            );
            assert!(
                !report
                    .manual_payloads
                    .iter()
                    .any(|payload| payload.path == config),
                "{config} is not a manual step"
            );
        }
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn replace_only_vehicle_delivery_is_explained()
    {
        let root = test_root("replace_only_vehicle");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let replace_only = root.join("replace-only.zip");
        write_zip_package(
            &replace_only,
            &[("[Replace]/vehicles.meta", "<xml/>")],
        );
        let report = analyze_package(&replace_only, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .context_hints
                .iter()
                .any(|hint| hint.contains("replace-only")),
            "{:?}",
            report.context_hints
        );

        let both = root.join("both.zip");
        write_zip_package(
            &both,
            &[
                ("Car/[Replace]/vehicles.meta", "<xml/>"),
                ("Car/[Add-On]/dlc.rpf", "PK"),
            ],
        );
        let report = analyze_package(&both, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            !report
                .context_hints
                .iter()
                .any(|hint| hint.contains("replace-only")),
            "a package shipping both deliveries needs no hint: {:?}",
            report.context_hints
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn naturalvision_style_parts_and_addon_pairs_are_classified()
    {
        // Real shape: NaturalVision Evolved (E:/Mods/Gta 5/Graphics): a
        // two-part installer where the parts are cumulative, and Optional
        // Add-Ons holding INSTALL/UNINSTALL .oiv pairs, with entry-level
        // choices such as trash density.
        let root = test_root("naturalvision_shape");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("nve.zip");
        write_zip_package(
            &package,
            &[
                ("NV Installer - PART ONE.oiv", "PK"),
                ("NV Installer - PART TWO.oiv", "PK"),
                (
                    "Optional Add-Ons/13. Darker Nights/INSTALL - Darker Nights.oiv",
                    "PK",
                ),
                (
                    "Optional Add-Ons/13. Darker Nights/UNINSTALL - Darker Nights.oiv",
                    "PK",
                ),
                (
                    "Optional Add-Ons/12. Trash Modifier/Default Trash Density/INSTALL - Default Trash Density.oiv",
                    "PK",
                ),
                (
                    "Optional Add-Ons/12. Trash Modifier/More Trash Density/INSTALL - More Trash Density.oiv",
                    "PK",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let payload = |suffix: &str| {
            report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(suffix))
                .expect("payload is listed")
        };
        let part_one = payload("PART ONE.oiv");
        let part_two = payload("PART TWO.oiv");
        assert_eq!(part_one.tool, "OpenIV");
        assert_eq!(part_two.tool, "OpenIV");
        assert!(
            part_one.choice_group.is_none() && part_two.choice_group.is_none(),
            "installer parts are cumulative, not a choice"
        );
        assert_eq!(payload("INSTALL - Darker Nights.oiv").tool, "OpenIV");
        assert_eq!(payload("UNINSTALL - Darker Nights.oiv").tool, "uninstall");
        assert_eq!(payload("INSTALL - Default Trash Density.oiv").tool, "OpenIV");
        assert_eq!(payload("INSTALL - More Trash Density.oiv").tool, "OpenIV");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.contains("Default Trash Density"))
                && report
                    .option_groups
                    .iter()
                    .any(|option| option.contains("More Trash Density")),
            "the density folders are one level choice: {:?}",
            report.option_groups
        );
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.contains("Optional Add-Ons")),
            "{:?}",
            report.option_groups
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn drivev_style_package_separates_install_uninstall_and_destinations()
    {
        // Real shape: E:/Mods/Gta 5/gameplay/ab5ad3-DriveV 7.0 — an Install
        // and Uninstall OpenIV package, a FiveM resource folder, and Optional
        // Traffic Edits holding the game's originals under Uninstall/. The
        // readme gives the archive destination for the traffic files.
        let root = test_root("drivev_shape");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("drivev.zip");
        write_zip_package(
            &package,
            &[
                ("Install.oiv", "PK"),
                ("Uninstall.oiv", "PK"),
                ("FiveM/vehicles.meta", "<xml/>"),
                ("FiveM/__resource.lua", "resource"),
                ("Optional Traffic Edits/popcycle.dat", "traffic"),
                (
                    "Optional Traffic Edits/Uninstall/popcycle.dat",
                    "original",
                ),
                (
                    "Installation readme.txt",
                    "Optional Traffic Edits installation path : Mods/Update/update.rpf/common/data/
",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let payload = |suffix: &str| {
            report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(suffix))
        };
        assert_eq!(
            payload("Install.oiv").map(|payload| payload.tool.as_str()),
            Some("OpenIV")
        );
        assert_eq!(
            payload("Uninstall.oiv").map(|payload| payload.tool.as_str()),
            Some("uninstall")
        );
        assert_eq!(
            payload("Optional Traffic Edits/popcycle.dat")
                .map(|payload| payload.tool.as_str()),
            Some("OpenIV"),
            "the readme-declared archive destination makes this an OpenIV step"
        );
        assert_eq!(
            payload("Optional Traffic Edits/Uninstall/popcycle.dat")
                .map(|payload| payload.tool.as_str()),
            Some("uninstall"),
            "the originals under Uninstall/ are removal steps"
        );
        assert!(report
            .option_groups
            .iter()
            .any(|option| option == "Optional Traffic Edits"));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn fluffy_modinfo_metadata_is_collected()
    {
        let root = test_root("fluffy_modinfo");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("dmc5-mod.zip");
        write_zip_package(
            &package,
            &[
                (
                    "PinkSherry/modinfo.ini",
                    "name: Pink Sherry
version: v1.0
author: Someone
screenshot: SS.png
",
                ),
                ("PinkSherry/natives/x64/test.tex", "texture"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let metadata = report
            .package_metadata
            .iter()
            .find(|metadata| metadata.format == "fluffy-modinfo")
            .expect("the Fluffy modinfo is package metadata");
        assert_eq!(metadata.name.as_deref(), Some("Pink Sherry"));
        assert_eq!(metadata.version.as_deref(), Some("v1.0"));
        assert_eq!(metadata.screenshot.as_deref(), Some("SS.png"));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_archive_destination_becomes_an_openiv_step()
    {
        let root = test_root("readme_archive_destination");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("config.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Gameconfig Installation path : Mods/Update/update.rpf/common/data/ back up your gameconfig then change whichever you want.\n",
                ),
                ("Gta Config/For More Mods/2x traffic/gameconfig.xml", "<xml/>"),
                ("Gta Config/For More Mods/2x traffic/notes.txt", "notes"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let payload = report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with("gameconfig.xml"))
            .expect("the readme-named file is a manual step");
        assert_eq!(payload.tool, "OpenIV");
        assert!(
            payload.reason.contains("update.rpf/common/data"),
            "the readme destination is carried into the step: {}",
            payload.reason
        );
        let evidence = payload.readme_evidence.as_deref().unwrap_or_default();
        assert!(evidence.contains("README.txt"));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn sibling_installer_versions_share_a_choice_group()
    {
        let root = test_root("installer_choice_group");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("traffic.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Then in OpenIV go Tools->Package Installer and select one of the two mod versions to install.",
                ),
                ("Traffic/Realism Version.oiv", "oiv"),
                ("Traffic/Variety Version.oiv", "oiv"),
                ("Traffic/Setup Part One.oiv", "oiv"),
                ("Traffic/Setup Part Two.oiv", "oiv"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let group = |suffix: &str| {
            report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(suffix))
                .and_then(|payload| payload.choice_group.clone())
        };
        let realism = group("Realism Version.oiv");
        assert!(realism.is_some(), "the version pair is a choice");
        assert_eq!(realism, group("Variety Version.oiv"));
        assert!(
            group("Setup Part One.oiv").is_none(),
            "sequential installer parts are cumulative, not alternatives"
        );
        assert!(group("Setup Part Two.oiv").is_none());
        assert!(report
            .context_hints
            .iter()
            .any(|hint| hint.contains("alternative")));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrapper_and_injector_versions_are_options()
    {
        let root = test_root("enb_delivery_modes");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("enb.zip");
        write_zip_package(
            &package,
            &[
                ("Injector version/Injector.ini", "config"),
                ("Injector version/enbseries.dll", "runtime"),
                ("Wrapper version/d3d9.dll", "runtime"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("Injector version")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.ends_with("Wrapper version")),
            "options: {options:?}"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn architecture_folders_are_options()
    {
        let root = test_root("architecture_folders");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("dll-pack.zip");
        write_zip_package(
            &package,
            &[
                ("DXVK/x64/d3d9.dll", "runtime"),
                ("DXVK/x32/d3d9.dll", "runtime"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("x64")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.ends_with("x32")),
            "options: {options:?}"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn generic_folder_names_are_not_readme_evidence()
    {
        let root = test_root("evidence_precision");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("textures.zip");
        write_zip_package(
            &package,
            &[
                ("Main Files/pc/textures/coronas.wtd", "texture"),
                ("Readme.txt", "Optionals/Improvements/HD Blood Textures/Readme.txt: Better looking blood textures.\n"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let payload = report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with("coronas.wtd"))
            .expect("the texture is a manual payload");
        assert!(
            payload.readme_evidence.is_none(),
            "a generic folder name must not match prose: {:?}",
            payload.readme_evidence
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn episode_overlay_trees_are_not_alternatives()
    {
        let root = test_root("episode_overlays");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("console-hud.zip");
        write_zip_package(
            &package,
            &[
                ("update/common/data/hud.dat", "hud"),
                ("update/TBoGT/common/data/hud.dat", "hud"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report.option_groups.is_empty(),
            "base and episode overlays are cumulative, not choices: {:?}",
            report.option_groups
        );
        assert_eq!(report.install_candidates.len(), 2);
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn edition_folders_inside_an_option_are_one_choice_with_cumulative_episodes()
    {
        let root = test_root("edition_family");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("extra.zip");
        write_zip_package(
            &package,
            &[
                ("Additional options/Filters/IV/pc/data/x.dat", "iv"),
                ("Additional options/Filters/EFLC/TLAD/common/data/x.dat", "tlad"),
                ("Additional options/Filters/EFLC/TBoGT/common/data/x.dat", "tbogt"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let has = |suffix: &str| {
            report
                .option_groups
                .iter()
                .any(|option| option.ends_with(suffix))
        };
        assert!(has("Filters/IV"), "{:?}", report.option_groups);
        assert!(has("Filters/EFLC"), "{:?}", report.option_groups);
        assert!(
            !report
                .option_groups
                .iter()
                .any(|option| option.contains("TLAD") || option.contains("TBoGT")),
            "episode trees inside an edition are cumulative: {:?}",
            report.option_groups
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn extensionless_file_names_are_not_readme_evidence()
    {
        let root = test_root("extensionless_evidence");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("sounds.zip");
        write_zip_package(
            &package,
            &[
                ("Mod/Sounds/WEAPONS", "audio"),
                ("Mod/Tool.asi", "plugin"),
                (
                    "Installation and Info.txt",
                    "SupremacyArms offers balanced weapons and new explosion sounds.\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let payload = report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with("WEAPONS"))
            .expect("the extensionless file is a manual payload");
        assert!(
            payload.readme_evidence.is_none(),
            "an ordinary word is not evidence: {:?}",
            payload.readme_evidence
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn quality_tiers_are_options()
    {
        let root = test_root("quality_tiers");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("graphics.zip");
        write_zip_package(
            &package,
            &[
                ("SA DirectX/1 - High/d3d9.dll", "runtime"),
                ("SA DirectX/2 - Medium/d3d9.dll", "runtime"),
                ("SA DirectX/3 - Low/d3d9.dll", "runtime"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("1 - High")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.ends_with("3 - Low")),
            "options: {options:?}"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_config_follows_a_script_with_an_author_suffix()
    {
        let root = test_root("script_config_prefix");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("cleo.zip");
        write_zip_package(
            &package,
            &[
                ("Interface/cleo/Enhance ParticleTXD (Junior_Djjr).cs", "script"),
                ("Interface/cleo/Enhance ParticleTXD.ini", "[Options]"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report.install_candidates.iter().any(|candidate| candidate
                .file_paths
                .iter()
                .any(|path| path.ends_with("Enhance ParticleTXD.ini"))),
            "the script config is part of the plan"
        );
        assert!(
            !report
                .manual_payloads
                .iter()
                .any(|payload| payload.path.ends_with("Enhance ParticleTXD.ini")),
            "the script config is not a manual step"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_modloader_folder_phrase_still_names_the_tree()
    {
        let root = test_root("modloader_phrase");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("sounds.zip");
        write_zip_package(
            &package,
            &[
                ("to modloader/Vehicle Sounds/data/audio.dat", "audio"),
                ("to SA folder/gta_sa.exe", "exe"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report.install_candidates.iter().any(|candidate| candidate
                .component_paths
                .contains(&Component::ModLoaderContent)),
            "the phrased folder is ModLoader content"
        );
        assert!(
            report
                .manual_payloads
                .iter()
                .any(|payload| payload.path.ends_with("gta_sa.exe")
                    && payload.tool == "game executable"),
            "the bundled executable is still a manual step"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    /// Each operation as source -> target (files), for assertion messages.
    fn describe(plan: &InstallPlan) -> Vec<String>
    {
        return plan
            .operations
            .iter()
            .map(|operation| format!("{} -> {} ({})", operation.source_root, operation.target_root.display(), operation.file_count))
            .collect();
    }

    fn plan_without_includes(report: &PackageReport, root: &Path) -> InstallPlan
    {
        let options = CommandOptions {
            game_root: root.to_path_buf(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        return build_install_plan(report, &options);
    }

    #[test]
    fn a_package_root_payload_leaves_an_unselected_option_out()
    {
        // A payload rooted at the package itself (`.`) never counted any
        // option as inside it, so one operation copied the whole tree: the
        // plan listed `Extras` as skipped and installed it anyway.
        let root = test_root("root_payload_option");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let package = root.join("cars.zip");
        write_zip_package(
            &package,
            &[
                ("data/handling.cfg", "base"),
                ("models/car.dff", "model"),
                ("Extras/data/handling.cfg", "extra"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze");
        assert!(
            report.option_groups.iter().any(|group| group == "Extras"),
            "options: {:?}",
            report.option_groups
        );

        let plan = plan_without_includes(&report, &root);

        let planned: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
        assert_eq!(planned, 2, "{:#?}", describe(&plan));
        let data = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("data"))
            .unwrap_or_else(|| panic!("data is its own root: {:#?}", describe(&plan)));
        assert!(
            data.target_root.ends_with("data"),
            "data keeps its folder: {}",
            data.target_root.display()
        );
        remove_directory_if_exists(&root).expect("remove fixture");
    }

    #[test]
    fn a_split_payload_with_an_option_inside_still_installs_its_main_files()
    {
        // MyMod/ holds a CLEO script and its text (two target kinds, so it is
        // installed file by file) beside an Optional/ folder. Holding an option
        // made the whole source count as optional, and every file of it,
        // the main script included, was skipped.
        let root = test_root("split_with_option");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let package = root.join("mymod.zip");
        write_zip_package(
            &package,
            &[
                ("MyMod/MyMod.cs", "script"),
                ("MyMod/MyMod.fxt", "text"),
                ("MyMod/Optional/extra.cs", "extra"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze");
        let installs = |plan: &InstallPlan, path: &str| {
            return plan
                .operations
                .iter()
                .any(|operation| operation.source_root.eq_ignore_ascii_case(path));
        };
        let installs_option = |plan: &InstallPlan| {
            return plan.operations.iter().any(|operation| {
                operation
                    .source_root
                    .to_ascii_lowercase()
                    .starts_with("mymod/optional")
            });
        };

        let plan = plan_without_includes(&report, &root);

        assert!(installs(&plan, "MyMod/MyMod.cs"), "{:#?}", describe(&plan));
        assert!(!installs_option(&plan), "{:#?}", describe(&plan));
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::from(["MyMod/Optional".to_string()]),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let selected = build_install_plan(&report, &options);
        assert!(installs_option(&selected), "{:#?}", describe(&selected));
        assert!(installs(&selected, "MyMod/MyMod.cs"), "{:#?}", describe(&selected));
        remove_directory_if_exists(&root).expect("remove fixture");
    }

    #[test]
    fn choosing_a_texture_variant_keeps_the_files_every_variant_shares()
    {
        // HD/SD texture folders beside the car's model and data: choosing HD
        // installed only the HD folder and silently dropped car.dff and
        // vehicles.ide, which every variant needs.
        let root = test_root("variant_shared_files");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let package = root.join("mycar.zip");
        write_zip_package(
            &package,
            &[
                ("MyCar/models/car.dff", "model"),
                ("MyCar/data/vehicles.ide", "ide"),
                ("MyCar/textures/HD/car.txd", "hd"),
                ("MyCar/textures/SD/car.txd", "sd"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze");
        assert!(
            report.option_groups.iter().any(|group| group == "MyCar/textures/HD"),
            "options: {:?}",
            report.option_groups
        );
        let mut options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        options.includes.insert("MyCar/textures/HD".to_string());

        let plan = build_install_plan(&report, &options);

        let sources: Vec<String> = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.to_ascii_lowercase())
            .collect();
        let planned: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
        assert_eq!(planned, 3, "{:#?}", describe(&plan));
        assert!(sources.iter().any(|source| source == "mycar/textures/hd"), "{sources:?}");
        assert!(!sources.iter().any(|source| source.contains("/sd")), "{sources:?}");
        remove_directory_if_exists(&root).expect("remove fixture");
    }

    #[test]
    fn a_folder_split_off_around_an_option_keeps_its_own_folder()
    {
        // With an option beside it, a payload is split into its children, and
        // every child folder was sent to the payload's own target: the files
        // of `MyScript/MyScript/` landed directly in CLEO, not in CLEO/MyScript.
        let root = test_root("split_child_folder");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let package = root.join("myscript.zip");
        write_zip_package(
            &package,
            &[
                ("MyScript/MyScript.cs", "script"),
                ("MyScript/MyScript/data.dat", "data"),
                ("MyScript/Settings/hard.ini", "[x]"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze");

        let plan = plan_without_includes(&report, &root);

        let child = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("MyScript/MyScript"))
            .unwrap_or_else(|| panic!("the child folder is a root: {:#?} {:?}", describe(&plan), report.option_groups));
        let script = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("MyScript/MyScript.cs"))
            .unwrap_or_else(|| panic!("the script is a root: {:#?}", describe(&plan)));
        assert_eq!(child.target_root, script.target_root.join("MyScript"));
        remove_directory_if_exists(&root).expect("remove fixture");
    }

    #[test]
    fn hd_and_sd_versions_are_options()
    {
        let root = test_root("hd_sd_options");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("bottles.zip");
        write_zip_package(
            &package,
            &[
                ("Bottles/Mobile/HD Version/bottle.dff", "model"),
                ("Bottles/Mobile/SD Version/bottle.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("HD Version")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.ends_with("SD Version")),
            "options: {options:?}"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn conditional_sentence_folders_are_options()
    {
        let root = test_root("conditional_folders");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        // A folder package lists its directories, which is what option
        // detection reads; a zip fixture in this test helper lists files only.
        let package = root.join("retexture");
        fs::create_dir_all(package.join("Willowfield/modloader/Willowfield"))
            .expect("create payload dir");
        fs::write(
            package.join("Willowfield/modloader/Willowfield/ground.dff"),
            b"model",
        )
        .expect("write payload");
        let conditional = package.join("Willowfield/If you also use 'Other Mod' add this");
        fs::create_dir_all(conditional.join("modloader/Extra"))
            .expect("create conditional modloader dir");
        fs::write(conditional.join("modloader/Extra/ground.dff"), b"model")
            .expect("write conditional payload");
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options
                .iter()
                .any(|group| group.contains("If you also use 'Other Mod' add this")),
            "options: {options:?}"
        );
        assert!(
            !options
                .iter()
                .any(|group| group.contains("modloader/Willowfield")),
            "the main payload is not an alternative: {options:?}"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn load_after_lines_name_their_target()
    {
        assert_eq!(
            super::load_after_target_from_line("load after Proper Fixes."),
            Some("Proper Fixes".to_string())
        );
        assert_eq!(
            super::load_after_target_from_line("priority after 'RoSA Project Evolved'"),
            Some("RoSA Project Evolved".to_string())
        );
        assert_eq!(
            super::load_after_target_from_line("this must load after the game"),
            None
        );
        assert_eq!(super::load_after_target_from_line("load after"), None);
        assert_eq!(
            super::load_after_target_from_line("load after all other mods, then start"),
            None
        );
    }

    #[test]
    fn load_before_lines_name_their_target()
    {
        assert_eq!(
            super::load_before_target_from_line("load before Proper Fixes."),
            Some("Proper Fixes".to_string())
        );
        assert_eq!(
            super::load_before_target_from_line("priority before 'RoSA Project Evolved'"),
            Some("RoSA Project Evolved".to_string())
        );
        assert_eq!(
            super::load_before_target_from_line("this must load before the game"),
            None
        );
        assert_eq!(super::load_before_target_from_line("load before"), None);
        // A phrase inside another word is not an ordering instruction.
        assert_eq!(
            super::load_before_target_from_line("download before running the game"),
            None
        );
        assert!(!super::has_load_before_marker("download before running the game"));
        assert!(super::has_load_before_marker("this loads before the rest"));
    }

    #[test]
    fn ordering_targets_prefer_the_marker_line()
    {
        // Two adjacent ordering sentences must not bleed into one another.
        assert_eq!(
            super::load_after_target_from_contexts(
                "load after proper fixes",
                "load after proper fixes load before overlay base"
            ),
            Some("proper fixes".to_string())
        );
        // A wrapped instruction still finds its name in the paragraph.
        assert_eq!(
            super::load_after_target_from_contexts("load after", "load after wrapped target"),
            Some("wrapped target".to_string())
        );
        assert_eq!(
            super::load_before_target_from_contexts("load before overlay base", "load before overlay base"),
            Some("overlay base".to_string())
        );
    }

    #[test]
    fn saints_row_loose_overrides_are_plan_content()
    {
        let root = test_root("sr3_loose_overrides");
        fs::write(root.join("SaintsRowTheThird.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("nude.zip");
        write_zip_package(
            &package,
            &[
                ("Mod/customization.xtbl", "table"),
                (
                    "Mod/options/Waxed/customize_player.asm_pc",
                    "asm",
                ),
                (
                    "Mod/options/Pubic/customize_player.asm_pc",
                    "asm",
                ),
                ("Mod/Image.jpg", "image"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .install_candidates
                .iter()
                .any(|candidate| candidate.file_paths.iter().any(|path| path
                    == "Mod/customization.xtbl")),
            "the loose override is plan content"
        );
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("Waxed")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.ends_with("Pubic")),
            "options: {options:?}"
        );
        assert!(
            report
                .manual_payloads
                .iter()
                .all(|payload| !payload.path.contains("customization.xtbl")
                    && !payload.path.ends_with(".jpg")),
            "loose overrides and documentation are not manual steps"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
