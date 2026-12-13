
    fn analyze_package_error(package: &Path, root: &Path) -> AppError
    {
        return analyze_package(package, root)
            .map(|_| ())
            .expect_err("test package should fail analysis");
    }

    fn write_zip_package_bytes(path: &Path, entries: &[(&str, &[u8])])
    {
        let file = fs::File::create(path).fixture("the test fixture is created before this assertion reads it");
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for (name, bytes) in entries
        {
            zip.start_file(*name, options).fixture("the test fixture is created before this assertion reads it");
            zip.write_all(bytes).fixture("the test fixture is created before this assertion reads it");
        }
        zip.finish().fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn add_on_and_replace_choices_are_mutually_exclusive_options()
    {
        let root = test_root("addon_replace_options");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the add-on archive is a manual payload");
        assert!(archive.reason.contains("dlclist.xml"));
        // Documentation inside a choice folder is not a payload.
        assert!(
            !report
                .manual_payloads
                .iter()
                .any(|payload| payload.path.to_ascii_lowercase().ends_with("readme.txt"))
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrapped_add_on_and_replace_folders_are_options()
    {
        let root = test_root("wrapped_addon_options");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_lines_describing_payloads_are_attached_as_evidence()
    {
        let root = test_root("payload_evidence");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
        let evidence = |suffix: &str| {
            report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(suffix))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|| panic!("payload {suffix} is listed"))
                .readme_evidence
                .clone()
        };
        let full_mod = evidence("RSE5.3_StandardFull.oiv").fixture("the oiv has evidence");
        assert!(full_mod.contains("Full Mod"), "evidence: {full_mod}");
        let fivem = evidence("RESIDENT.rpf").fixture("the folder description applies");
        assert!(fivem.contains("Fivem"), "evidence: {fivem}");
        assert!(
            evidence("thing.dat").is_none(),
            "an undescribed payload gets no evidence"
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn single_player_and_fivem_folders_are_options()
    {
        let root = test_root("installation_modes");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("modes-car.zip");
        write_zip_package(
            &package,
            &[
                ("765ltv2/FiveM/765lt/stream/765lt.yft", "model"),
                ("765ltv2/SP - OIV/765lt.oiv", "archive"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_tables_describing_payload_choices_become_insights()
    {
        let root = test_root("readme_choice");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
        let insight = report
            .readme_insights
            .iter()
            .find(|insight| insight.rule_id == "readme.choice-table")
            .fixture("the described choice is an insight");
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
            .fixture("the test fixture is created before this assertion reads it");
        assert!(
            !report
                .readme_insights
                .iter()
                .any(|insight| insight.rule_id == "readme.choice-table")
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }


    #[test]
    fn a_config_beside_its_plugin_follows_it()
    {
        let root = test_root("plugin_config_sibling");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
        for config in a_config_beside_its_plugin_follows_it_cases()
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
            .fixture("the test fixture is created before this assertion reads it");
    }


    /// Cases for `a_config_beside_its_plugin_follows_it`, declared apart from the logic that reads them.
    fn a_config_beside_its_plugin_follows_it_cases() -> Vec<&'static str>
    {
        return vec!["ZolikaPatch.ini", "ZolikaPatch.toml"];
    }
    #[test]
    fn replace_only_vehicle_delivery_is_explained()
    {
        let root = test_root("replace_only_vehicle");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let replace_only = root.join("replace-only.zip");
        write_zip_package(
            &replace_only,
            &[("[Replace]/vehicles.meta", "<xml/>")],
        );
        let report = analyze_package(&replace_only, &root)
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
        assert!(
            !report
                .context_hints
                .iter()
                .any(|hint| hint.contains("replace-only")),
            "a package shipping both deliveries needs no hint: {:?}",
            report.context_hints
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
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
            .fixture("the test fixture is created before this assertion reads it");
        let payload = |suffix: &str| {
            report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(suffix))
                .fixture("payload is listed")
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
            .fixture("the test fixture is created before this assertion reads it");
    }

    fn write_zip_package(path: &Path, entries: &[(&str, &str)])
    {
        let file = fs::File::create(path).fixture("the test fixture is created before this assertion reads it");
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for (name, text) in entries
        {
            zip.start_file(*name, options).fixture("the test fixture is created before this assertion reads it");
            zip.write_all(text.as_bytes()).fixture("the test fixture is created before this assertion reads it");
        }
        zip.finish().fixture("the test fixture is created before this assertion reads it");
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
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
