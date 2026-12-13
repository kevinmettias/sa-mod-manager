
    #[test]
    fn a_modloader_folder_phrase_still_names_the_tree()
    {
        let root = test_root("modloader_phrase");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("sounds.zip");
        write_zip_package(
            &package,
            &[
                ("to modloader/Vehicle Sounds/data/audio.dat", "audio"),
                ("to SA folder/gta_sa.exe", "exe"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
    }

#[test]
    fn a_package_root_payload_leaves_an_unselected_option_out()
    {
        // A payload rooted at the package itself (`.`) never counted any
        // option as inside it, so one operation copied the whole tree: the
        // plan listed `Extras` as skipped and installed it anyway.
        let root = test_root("root_payload_option");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("cars.zip");
        write_zip_package(
            &package,
            &[
                ("data/handling.cfg", "base"),
                ("models/car.dff", "model"),
                ("Extras/data/handling.cfg", "extra"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze");
        assert!(
            report.option_groups.iter().any(|group| group == "Extras"),
            "options: {:?}",
            report.option_groups
        );

        let plan = plan_without_includes(&report, &root);

        let planned: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
        assert_eq!(planned, SAMPLE_TWO_02, "{:#?}", describe_plan(&plan));
        let data = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("data"))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("data is its own root: {:#?}", describe_plan(&plan)));
        assert!(
            data.target_root.ends_with("data"),
            "data keeps its folder: {}",
            data.target_root.display()
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_split_payload_with_an_option_inside_still_installs_its_main_files()
    {
        // MyMod/ holds a CLEO script and its text (two target kinds, so it is
        // installed file by file) beside an Optional/ folder. Holding an option
        // made the whole source count as optional, and every file of it,
        // the main script included, was skipped.
        let root = test_root("split_with_option");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("mymod.zip");
        write_zip_package(
            &package,
            &[
                ("MyMod/MyMod.cs", "script"),
                ("MyMod/MyMod.fxt", "text"),
                ("MyMod/Optional/extra.cs", "extra"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze");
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

        assert!(installs(&plan, "MyMod/MyMod.cs"), "{:#?}", describe_plan(&plan));
        assert!(!installs_option(&plan), "{:#?}", describe_plan(&plan));
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::from(["MyMod/Optional".to_string()]),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let selected = build_install_plan(&report, &options);
        assert!(installs_option(&selected), "{:#?}", describe_plan(&selected));
        assert!(installs(&selected, "MyMod/MyMod.cs"), "{:#?}", describe_plan(&selected));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn choosing_a_texture_variant_keeps_the_files_every_variant_shares()
    {
        // HD/SD texture folders beside the car's model and data: choosing HD
        // installed only the HD folder and silently dropped car.dff and
        // vehicles.ide, which every variant needs.
        let root = test_root("variant_shared_files");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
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
        let report = analyze_package(&package, &root).fixture("analyze");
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
        assert_eq!(planned, SAMPLE_THREE_02, "{:#?}", describe_plan(&plan));
        assert!(sources.iter().any(|source| source == "mycar/textures/hd"), "{sources:?}");
        assert!(!sources.iter().any(|source| source.contains("/sd")), "{sources:?}");
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_folder_split_off_around_an_option_keeps_its_own_folder()
    {
        // With an option beside it, a payload is split into its children, and
        // every child folder was sent to the payload's own target: the files
        // of `MyScript/MyScript/` landed directly in CLEO, not in CLEO/MyScript.
        let root = test_root("split_child_folder");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("myscript.zip");
        write_zip_package(
            &package,
            &[
                ("MyScript/MyScript.cs", "script"),
                ("MyScript/MyScript/data.dat", "data"),
                ("MyScript/Settings/hard.ini", "[x]"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze");

        let plan = plan_without_includes(&report, &root);

        let child = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("MyScript/MyScript"))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("the child folder is a root: {:#?} {:?}", describe_plan(&plan), report.option_groups));
        let script = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("MyScript/MyScript.cs"))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("the script is a root: {:#?}", describe_plan(&plan)));
        assert_eq!(child.target_root, script.target_root.join("MyScript"));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn hd_and_sd_versions_are_options()
    {
        let root = test_root("hd_sd_options");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("bottles.zip");
        write_zip_package(
            &package,
            &[
                ("Bottles/Mobile/HD Version/bottle.dff", "model"),
                ("Bottles/Mobile/SD Version/bottle.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn conditional_sentence_folders_are_options()
    {
        let root = test_root("conditional_folders");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        // A folder package lists its directories, which is what option
        // detection reads; a zip fixture in this test helper lists files only.
        let package = root.join("retexture");
        fs::create_dir_all(package.join("Willowfield/modloader/Willowfield"))
            .fixture("create payload dir");
        fs::write(
            package.join("Willowfield/modloader/Willowfield/ground.dff"),
            b"model",
        )
        .fixture("write payload");
        let conditional = package.join("Willowfield/If you also use 'Other Mod' add this");
        fs::create_dir_all(conditional.join("modloader/Extra"))
            .fixture("create conditional modloader dir");
        fs::write(conditional.join("modloader/Extra/ground.dff"), b"model")
            .fixture("write conditional payload");
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
    }

        /// Each operation as source -> target (files), for assertion messages.
    fn describe_plan(plan: &InstallPlan) -> Vec<String>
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
