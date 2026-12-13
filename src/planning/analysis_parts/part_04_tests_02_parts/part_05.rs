    #[test]
    fn a_folder_routed_on_its_own_is_not_also_copied_by_the_package_root()
    {
        // A car pack with loose models and a CLEO spawner: the models make
        // the package root (`.`) a ModLoader root, and CLEO/ is routed to the
        // game's CLEO folder. The root copied its whole tree, CLEO/ included,
        // so the spawner was deployed twice and ran twice: once by CLEO and
        // once by ModLoader's CLEO support from the mod's folder.
        let root = test_root("root_payload_routed_child");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("carpack.zip");
        write_zip_package(
            &package,
            &[
                ("CLEO/spawner.cs", "script"),
                ("models/car.dff", "model"),
                ("models/car.txd", "texture"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze");

        let plan = plan_without_includes(&report, &root);

        let planned: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
        // literal: allow: the fixture value is the specimen under judgment
        assert_eq!(planned, 3, "each file is placed once: {:#?}", describe_plan(&plan));
        let cleo: Vec<&InstallOperation> = plan
            .operations
            .iter()
            .filter(|operation| {
                let source = normalize_path(&operation.source_root).to_ascii_lowercase();
                return source == "." || source == "cleo";
            })
            .collect();
        assert_eq!(cleo.len(), 1, "one root places the spawner: {:#?}", describe_plan(&plan));
        assert!(
            cleo[0].target_root.ends_with("CLEO"),
            "and it is the CLEO root: {}",
            cleo[0].target_root.display()
        );
        let models = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("models"))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("models is its own root: {:#?}", describe_plan(&plan)));
        assert!(
            models.target_root.ends_with(Path::new("modloader").join("carpack").join("models"))
                || models.target_root.to_string_lossy().to_ascii_lowercase().replace('\\', "/").ends_with("carpack/models"),
            "the models keep their place in the mod's folder: {}",
            models.target_root.display()
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }


    #[test]
    fn a_loader_folder_beside_an_option_is_planned_like_without_one()
    {
        // A package holding an option folder is split into its parts around
        // the option. A literal `modloader/` folder among them took the
        // place of a named mod folder (`modloader/<name>`), and working out
        // its destination indexed past the end of its path: the import
        // panicked.
        for wrapper in a_loader_folder_beside_an_option_is_planned_like_without_one_cases()
        {
            let root = test_root("loader_folder_beside_option");
            fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
            let package = root.join("pack.zip");
            let files = [
                format!("{wrapper}modloader/MyMod/z.dff"),
                format!("{wrapper}data/handling.cfg"),
                format!("{wrapper}Optional/CLEO/b.cs"),
            ];
            let entries: Vec<(&str, &str)> = files.iter().map(|file| (file.as_str(), "content")).collect();
            write_zip_package(&package, &entries);
            let report = analyze_package(&package, &root).fixture("analyze");

            let plan = plan_without_includes(&report, &root);

            let loader = plan
                .operations
                .iter()
                .find(|operation| normalize_path(&operation.source_root).ends_with("modloader/MyMod"))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|| panic!("the named mod folder is its own root: {:#?}", describe_plan(&plan)));
            assert!(
                loader.target_root.ends_with(Path::new("modloader").join("100_pack")),
                "it installs into the package's loader folder, as without an option: {}",
                loader.target_root.display()
            );
            remove_directory_if_exists(&root).fixture("remove fixture");
        }
    }


    /// Cases for `a_loader_folder_beside_an_option_is_planned_like_without_one`, declared apart from the logic that reads them.
    fn a_loader_folder_beside_an_option_is_planned_like_without_one_cases() -> Vec<&'static str>
    {
        return vec!["", "Wrapper/"];
    }
    #[test]
    fn a_selected_option_with_its_own_candidate_is_planned_once()
    {
        // An ASI mod in a wrapper folder with an Extras/ option of models:
        // the wrapper is the ASI payload (game root) and holds the option, so
        // the payload is split around it. The selected option went in as a
        // part of the payload, at the payload's target, while its own
        // candidate planned it into the mod's ModLoader folder: the models
        // were deployed twice, once loose in the game's own models/ folder.
        let root = test_root("option_with_own_candidate");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("pack.zip");
        write_zip_package(
            &package,
            &[
                ("Wrapper/x.asi", "plugin"),
                ("Wrapper/Extras/models/e.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::from(["Wrapper/Extras".to_string()]),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        let plan = build_install_plan(&report, &options);

        let extras: Vec<&InstallOperation> = plan
            .operations
            .iter()
            .filter(|operation| normalize_path(&operation.source_root).eq_ignore_ascii_case("Wrapper/Extras"))
            .collect();
        assert_eq!(extras.len(), 1, "the option is planned once: {:#?}", describe_plan(&plan));
        assert!(
            extras[0].target_root.ends_with(Path::new("modloader").join("100_pack")),
            "by its own candidate: {}",
            extras[0].target_root.display()
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_zip_carrying_another_tools_manifest_json_still_imports()
    {
        // `manifest.json` is the manager's .wrap manifest name, but also a
        // common metadata file of other tools (a Thunderstore package's, for
        // one). Any package holding one had it read as a .wrap manifest and
        // was refused for declaring no install roots.
        let root = test_root("foreign_manifest_json");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("speedo.zip");
        write_zip_package(
            &package,
            &[
                ("CLEO/speedo.cs", "script"),
                ("manifest.json", r#"{"name": "Speedo", "version_number": "1.0.0", "dependencies": []}"#),
            ],
        );

        let report = analyze_package(&package, &root).fixture("a zip with a foreign manifest.json analyzes");

        let plan = plan_without_includes(&report, &root);
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root.eq_ignore_ascii_case("CLEO")),
            "its content is planned as usual: {:#?}",
            describe_plan(&plan)
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
