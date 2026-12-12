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

        let report = analyze_package(&package, &root).fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
        assert_eq!(copy.source.as_deref(), Some("scripts"));
        assert_eq!(copy.target.as_deref(), Some("CLEO"));
        assert!(copy.normalized_text.contains("destination cleo folder"));
        assert!(copy.confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "scripts");
        assert_eq!(plan.operations[0].target_root, root.join("CLEO"));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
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

        let report = analyze_package(&package, &root).fixture("the test fixture is created before this assertion reads it");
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
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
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
        fs::create_dir_all(package.join("models")).fixture("create fixture");
        fs::write(package.join("README.txt"), "Copy the files into gta3.img.").fixture("write fixture");
        fs::write(package.join("models").join("infernus.dff"), b"model").fixture("write fixture");
        fs::write(package.join("models").join("infernus.txd"), b"texture").fixture("write fixture");
        let report = analyze_package(&package, &root).fixture("analyze");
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
        assert_eq!(plan.operations.len(), 1, "{:#?}", describe_plan(&plan));
        assert_eq!(plan.operations[0].target_root, loader.join("gta3.img"));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn deep_analysis_reports_nested_archive_shape()
    {
        let root = test_root("deep_nested_shape");
        let inner = root.join("inner.zip");
        write_zip_package(&inner, &[("CLEO/nested.cs", "script")]);
        let inner_bytes = fs::read(&inner).fixture("the test fixture is created before this assertion reads it");
        let outer = root.join("outer.zip");
        write_zip_package_bytes(&outer, &[("mods/inner.zip", &inner_bytes)]);

        let shallow = analyze_package(&outer, &root).fixture("the test fixture is created before this assertion reads it");
        assert!(shallow.nested.is_empty());

        let deep = analyze_package_with_options(
            &outer,
            &root,
            AnalyzeOptions {
                deep: true,
            },
        )
        .fixture("the test fixture is created before this assertion reads it");
        assert_eq!(deep.nested.len(), 1);
        assert_eq!(deep.nested[0].path, "mods/inner.zip");
        assert_eq!(deep.nested[0].depth, 1);
        assert_eq!(deep.nested[0].shape, PackageShape::CleoPackage);
        assert_eq!(deep.nested[0].entry_count, 1);
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn deep_analysis_stops_at_the_depth_cap()
    {
        let root = test_root("deep_depth_cap");
        let payload_zip = root.join("leaf.zip");
        write_zip_package(&payload_zip, &[("CLEO/leaf.cs", "script")]);
        let mut payload = fs::read(&payload_zip).fixture("the test fixture is created before this assertion reads it");
        for level in 0..SAMPLE_LEVELS_02
        {
            let wrapper = root.join(format!("layer-{level}.zip"));
            let name = format!("layer-{level}.zip");
            write_zip_package_bytes(&wrapper, &[(name.as_str(), &payload)]);
            payload = fs::read(&wrapper).fixture("the test fixture is created before this assertion reads it");
        }
        let outer = root.join("deepest.zip");
        fs::write(&outer, &payload).fixture("the test fixture is created before this assertion reads it");

        let report = analyze_package_with_options(
            &outer,
            &root,
            AnalyzeOptions {
                deep: true,
            },
        )
        .fixture("the test fixture is created before this assertion reads it");
        // Layers 1..=3 are inspected; the fourth is past the cap.
        assert_eq!(report.nested.len(), super::DEEP_INSPECT_MAX_DEPTH);
        assert!(report.nested.iter().all(|info| info.depth <= super::DEEP_INSPECT_MAX_DEPTH));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn detected_option_sources_lists_optional_folders()
    {
        let root = test_root("detected_options");
        let package = root.join("options");
        fs::create_dir_all(package.join("Optional").join("Extra"))
            .fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(package.join("data"))
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(package.join("Optional").join("Extra").join("x.txd"), "texture")
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(package.join("data").join("handling.cfg"), "handling")
            .fixture("the test fixture is created before this assertion reads it");
        let report = analyze_package(&package, &root).fixture("the test fixture is created before this assertion reads it");
        assert!(report.option_groups.iter().any(|option| option.to_ascii_lowercase().contains("optional")));
        let sources = detected_option_sources(&report);
        assert!(sources.iter().any(|source| source.to_ascii_lowercase().contains("optional")));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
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
