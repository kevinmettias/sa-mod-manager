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
        assert_eq!(planned, 3, "each file is placed once: {:#?}", describe(&plan));
        let cleo: Vec<&InstallOperation> = plan
            .operations
            .iter()
            .filter(|operation| {
                let source = normalize_path(&operation.source_root).to_ascii_lowercase();
                return source == "." || source == "cleo";
            })
            .collect();
        assert_eq!(cleo.len(), 1, "one root places the spawner: {:#?}", describe(&plan));
        assert!(
            cleo[0].target_root.ends_with("CLEO"),
            "and it is the CLEO root: {}",
            cleo[0].target_root.display()
        );
        let models = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("models"))
            .unwrap_or_else(|| panic!("models is its own root: {:#?}", describe(&plan)));
        assert!(
            models.target_root.ends_with(Path::new("modloader").join("carpack").join("models"))
                || models.target_root.to_string_lossy().to_ascii_lowercase().replace('\\', "/").ends_with("carpack/models"),
            "the models keep their place in the mod's folder: {}",
            models.target_root.display()
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
