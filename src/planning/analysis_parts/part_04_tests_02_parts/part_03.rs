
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

    /// One fixture archive and the option-group suffixes it must offer.
    struct VersionOptionCase<'a>
    {
        root_name: &'a str,
        executable: &'a str,
        package: &'a str,
        entries: &'a [(&'a str, &'a str)],
        expected: &'a [&'a str],
    }

    /// Each fixture archive and the option-group suffixes it must offer.
    const SAMPLE_VERSION_OPTION_CASES: [VersionOptionCase<'static>; 2] = [
        VersionOptionCase {
            root_name: "enb_delivery_modes",
            executable: "GTAIV.exe",
            package: "enb.zip",
            entries: &[
                ("Injector version/Injector.ini", "config"),
                ("Injector version/enbseries.dll", "runtime"),
                ("Wrapper version/d3d9.dll", "runtime"),
            ],
            expected: &["Injector version", "Wrapper version"],
        },
        VersionOptionCase {
            root_name: "quality_tiers",
            executable: "gta_sa.exe",
            package: "graphics.zip",
            entries: &[
                ("SA DirectX/1 - High/d3d9.dll", "runtime"),
                ("SA DirectX/2 - Medium/d3d9.dll", "runtime"),
                ("SA DirectX/3 - Low/d3d9.dll", "runtime"),
            ],
            expected: &["1 - High", "3 - Low"],
        },
    ];

    #[test]
    fn version_folders_are_option_groups()
    {
        for case in SAMPLE_VERSION_OPTION_CASES
        {
            let root = test_root(case.root_name);
            fs::write(root.join(case.executable), b"exe")
                .expect("the test fixture is created before this assertion reads it");
            let package = root.join(case.package);
            write_zip_package(&package, case.entries);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = &report.option_groups;
            for suffix in case.expected
            {
                assert!(
                    options.iter().any(|group| group.ends_with(suffix)),
                    "{suffix}: {options:?}"
                );
            }
            remove_directory_if_exists(&root)
                .expect("the test fixture is created before this assertion reads it");
        }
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
        // GTA IV is 32-bit: its own build is no choice, the other stays one.
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("x64")),
            "options: {options:?}"
        );
        assert!(
            !options.iter().any(|group| group.ends_with("x32")),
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
        assert_eq!(report.install_candidates.len(), SAMPLE_TWO_02);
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
