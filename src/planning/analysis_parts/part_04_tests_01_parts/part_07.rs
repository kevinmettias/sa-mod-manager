    #[test]
    fn a_package_of_several_graphics_presets_offers_each_as_a_choice()
    {
        // Several ENB or ReShade presets in one package (`Preset Day/`,
        // `Preset Night/`) ship the same file names; they were left out of
        // automatic placement as variants "the option system chooses
        // between", but no option installed anything: choosing `Preset Night`
        // planned nothing, and two ReShade presets were not even offered.
        let root = test_root("graphics_presets");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases: Vec<(&str, &[(&str, &str)], &str, &str)> = vec![
            (
                "Enb.zip",
                &[
                    ("Pack/Preset Day/enbseries.ini", "[day]"),
                    ("Pack/Preset Day/enblocal.ini", "[local]"),
                    ("Pack/Preset Day/enbseries/enbeffect.fx.ini", "day effect"),
                    ("Pack/Preset Night/enbseries.ini", "[night]"),
                    ("Pack/Preset Night/enblocal.ini", "[local]"),
                    ("Pack/Preset Night/enbseries/enbeffect.fx.ini", "night effect"),
                ],
                "Pack/Preset Day",
                "Pack/Preset Night",
            ),
            (
                "ReShade.zip",
                &[
                    ("Pack/Realistic/ReShade.ini", "[realistic]"),
                    ("Pack/Realistic/Realistic.ini", "[preset]"),
                    ("Pack/Vivid/ReShade.ini", "[vivid]"),
                    ("Pack/Vivid/Vivid.ini", "[preset]"),
                ],
                "Pack/Realistic",
                "Pack/Vivid",
            ),
        ];
        for (name, files, first, second) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, files);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            for preset in [first, second]
            {
                assert!(report.option_groups.iter().any(|group| group == preset), "{name}: {preset} is offered: {:?}", report.option_groups);
            }
            let plan_with = |includes: BTreeSet<String>| {
                let options = CommandOptions {
                    game_root: root.clone(),
                    profile: "default".to_string(),
                    includes,
                    excludes: BTreeSet::new(),
                    write_manifest: false,
                };
                return build_install_plan(&report, &options);
            };
            assert!(plan_with(BTreeSet::new()).operations.is_empty(), "{name}: no preset is chosen for the user");
            let chosen = plan_with([second.to_string()].into_iter().collect());
            let sources: Vec<&str> = chosen.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            assert_eq!(sources, vec![second], "{name}: the chosen preset installs");
            assert!(
                chosen.operations.iter().all(|operation| operation.target_root == root),
                "{name}: beside the game executable"
            );
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_naming_the_plugins_folder_installs_the_plugin_there()
    {
        // "Copy IVTrainer.asi into your plugins folder" lost its folder: only
        // `.../plugins` spelled as a path was read as one, so the plugin went
        // to the game root. GTA IV's ASI loaders read plugins/, and Ultimate
        // ASI Loader reads it in every game.
        let root = test_root("plugins_folder_readme");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("trainer.zip");
        write_zip_package(
            &package,
            &[
                ("IVTrainer/IVTrainer.asi", "asi"),
                ("IVTrainer/readme.txt", "Copy IVTrainer.asi into your plugins folder.\n"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.contains("plugins folder"))
            .expect("the copy line is read as an instruction");
        assert_eq!(copy.target.as_deref(), Some("plugins"), "{}", copy.text);

        // CLEO's own plugin folder is not this one.
        let cleo_package = root.join("cleo-plugin.zip");
        write_zip_package(
            &cleo_package,
            &[
                ("Pack/Pack.cleo", "cleo"),
                ("Pack/readme.txt", "Copy Pack.cleo into your cleo_plugins folder.\n"),
            ],
        );
        let report = analyze_package(&cleo_package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let cleo_targets: Vec<Option<&str>> =
            report.readme_instructions.iter().map(|instruction| instruction.target.as_deref()).collect();
        assert!(!cleo_targets.contains(&Some("plugins")), "{cleo_targets:?}");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_naming_a_cleo_subfolder_installs_into_that_subfolder()
    {
        // "Copy Pack.cleo into your cleo_plugins folder" installed into CLEO/:
        // the mention of CLEO was read first, and the subfolder CLEO 5 loads
        // plugins from was lost unless the line spelled out CLEO/cleo_plugins.
        let root = test_root("cleo_subfolder_readme");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            ("plugin.zip", "Pack/Pack.cleo", "Copy Pack.cleo into your cleo_plugins folder.\n", "cleo_plugins"),
            ("text.zip", "Pack/Pack.fxt", "Put Pack.fxt in the cleo_text folder.\n", "cleo_text"),
            // "The CLEO plugins" names files; the folder named is CLEO.
            ("files.zip", "Pack/Pack.cleo", "Copy the CLEO plugins into your CLEO folder.\n", "CLEO"),
        ];
        for (name, payload, readme, expected) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, &[(payload, "x"), ("Pack/readme.txt", readme)]);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let targets: Vec<Option<&str>> =
                report.readme_instructions.iter().map(|instruction| instruction.target.as_deref()).collect();
            assert!(targets.contains(&Some(expected)), "{readme}: {targets:?}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_folder_a_readme_copies_from_is_not_copied_itself()
    {
        // "2. Copy the models folder from Main to your GTA folder" was read as
        // two copies, `Main/models -> models` and `Main -> Main`. The second
        // overruled the readme's other steps, and the plan copied all of Main
        // into a new Main folder in the game, where nothing loads.
        let root = test_root("copy_from_folder");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("hd.zip");
        write_zip_package(
            &package,
            &[
                ("Main/gta_sa_hd.asi", "asi"),
                ("Main/models/hd.txd", "txd"),
                (
                    "readme.txt",
                    "Installation:\n1. Copy gta_sa_hd.asi to your GTA folder.\n2. Copy the models folder from Main to your GTA folder, overwrite.\n",
                ),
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
        let placements: Vec<(String, PathBuf)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.clone(), operation.target_root.clone()))
            .collect();
        assert!(
            placements.contains(&("Main/gta_sa_hd.asi".to_string(), root.clone())),
            "the plugin goes to the game folder: {placements:?}"
        );
        // San Andreas keeps the originals: models go to the mod's ModLoader
        // folder as `models`, not over the game's own.
        assert!(
            placements.iter().any(|(source, target)| source == "Main/models" && target.ends_with("models")),
            "the models folder stays models: {placements:?}"
        );
        assert!(
            !placements.iter().any(|(_, target)| target.starts_with(root.join("Main"))),
            "nothing lands in a Main folder: {placements:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_lenny_mod_loader_package_installs_into_lml()
    {
        // Lenny's Mod Loader reads each mod's loose files from lml/<mod>/: an
        // install.xml and replacement models and textures (`stream/*.yft`).
        // GTA V declared no loose overlay folder, so the .yft read as archive
        // content for OpenIV and install.xml as a manual placement: a typical
        // LML mod imported with nothing to install.
        let root = test_root("lml_package");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("lml.zip");
        write_zip_package(
            &package,
            &[("lml/CoolMod/install.xml", "<xml/>"), ("lml/CoolMod/stream/car.yft", "yft")],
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
        let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();

        let manual: Vec<&str> = report.manual_payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert!(manual.is_empty(), "nothing is left to OpenIV or by hand: {manual:?}");
        assert!(!targets.is_empty(), "the mod installs");
        assert!(
            targets.iter().all(|target| target.starts_with(root.join("lml").join("CoolMod"))),
            "{targets:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_gta_iv_loose_texture_replacement_is_copied_into_pc_textures()
    {
        // GTA IV keeps its HUD, font and loading-screen textures loose in
        // pc/textures/, and a mod replacing one ships it at that path. The
        // .wtd fell to the OpenIV rule ("game archive content must be inserted
        // with OpenIV") though no archive is involved, and nothing installed.
        let root = test_root("iv_loose_textures");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("screens.zip");
        write_zip_package(&package, &[("Screens/pc/textures/loadingscreens.wtd", "wtd")]);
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

        let manual: Vec<&str> = report.manual_payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert!(manual.is_empty(), "no OpenIV step for a loose file: {manual:?}");
        let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();
        assert_eq!(targets, vec![root.join("pc")], "the package's pc/ tree lands on the game's");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_lone_timecyc_installs_into_its_modloader_folder()
    {
        // A timecyc (weather) mod is often its timecyc.dat alone. ModLoader
        // reads it by name from a mod folder, as it reads handling.cfg; but
        // only data files ModLoader merges were recognised loose, so the
        // file was left as a manual placement and the mod installed nothing.
        let root = test_root("lone_timecyc");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("weather.zip");
        write_zip_package(&package, &[("timecyc.dat", "weather"), ("popcycle.dat", "people")]);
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

        let manual: Vec<&str> = report.manual_payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert!(manual.is_empty(), "nothing is left to place by hand: {manual:?}");
        let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();
        assert!(!targets.is_empty(), "the mod installs");
        assert!(targets.iter().all(|target| target.starts_with(root.join("modloader"))), "{targets:?}");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_that_says_replace_or_overwrite_places_the_file()
    {
        // "Copy handling.dat to your GTA IV\common\data folder" installed the
        // file; "Replace handling.dat in your GTA IV\common\data folder" and
        // "Overwrite carcols.dat in GTAIV/common/data" were not read as
        // instructions at all, and on GTA IV, with no ModLoader to find a
        // loose data file by name, the mod installed nothing.
        let root = test_root("replace_verbs");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            ("replace.zip", "handling.dat", "Replace handling.dat in your GTA IV\\common\\data folder.\n"),
            ("overwrite.zip", "carcols.dat", "Overwrite carcols.dat in GTAIV/common/data with this file.\n"),
        ];
        for (name, file, readme) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, &[(file, "data"), ("readme.txt", readme)]);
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
            let placements: Vec<(String, PathBuf)> = plan
                .operations
                .iter()
                .map(|operation| (operation.source_root.clone(), operation.target_root.clone()))
                .collect();
            assert_eq!(placements, vec![(file.to_string(), root.join("common").join("data"))], "{readme}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_steps_for_players_without_modloader_are_not_applied()
    {
        // A readme offering two methods ("Installation (Mod Loader): copy
        // the folder to modloader" and "Installation (without Mod Loader):
        // replace the files in gta3.img") had its second method applied over
        // the first: the folder went into modloader/<mod>/gta3.img, the
        // archive route for players who do not use ModLoader.
        let root = test_root("without_modloader_section");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("roads.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Pack/readme.txt",
                    "Installation (Mod Loader):\n- copy the \"Better Roads\" folder to modloader\n\nInstallation (without Mod Loader):\n- replace the files in gta3.img\n",
                ),
                ("Pack/Better Roads/road.txd", "t"),
                ("Pack/Better Roads/road.dff", "d"),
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
        let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();

        assert_eq!(targets, vec![root.join("modloader").join("100_roads")], "the ModLoader method applies");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_naming_one_loader_data_file_keeps_the_rest_of_the_mod_folder()
    {
        // "Copy handling.cfg to your GTA SA data folder" in a handling mod
        // that also ships vehicles.ide narrowed the install to handling.cfg
        // alone: vehicles.ide was dropped from the plan, though ModLoader
        // reads both by name from the mod folder the layout already chose.
        let root = test_root("named_loader_data_file");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            ("copy.zip", "Copy handling.cfg to your GTA SA data folder.\n"),
            ("replace.zip", "Replace handling.cfg in your GTA SA data folder with the one included.\n"),
        ];
        for (name, readme) in cases
        {
            let package = root.join(name);
            write_zip_package(
                &package,
                &[
                    ("Realistic Handling/handling.cfg", "; handling"),
                    ("Realistic Handling/vehicles.ide", "cars"),
                    ("Realistic Handling/readme.txt", readme),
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
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            let loader = root.join("modloader");
            let in_loader = plan.operations.iter().all(|operation| operation.target_root.starts_with(&loader));

            assert_eq!(sources, vec!["Realistic Handling"], "{readme}");
            assert!(in_loader, "{readme}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_portuguese_or_spanish_readme_places_the_files_it_names()
    {
        // Spanish and Portuguese are language packs the readme reader knows,
        // but only "copiar", "copie" and "instalar" counted as install verbs.
        // "Coloque o arquivo Script.cs na pasta CLEO" and "Pon la carpeta
        // Coche dentro de modloader" were not read at all: the whole wrapper
        // was installed, the readme copied into CLEO beside the script.
        let root = test_root("portuguese_spanish_readmes");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            (
                "script.zip",
                vec![
                    ("Pack/Script.cs", "cs"),
                    ("Pack/Leia-me.txt", "Coloque o arquivo Script.cs na pasta CLEO.\n"),
                ],
                "Pack/Script.cs",
            ),
            (
                "car.zip",
                vec![
                    ("Pack/Coche/coche.dff", "d"),
                    ("Pack/Coche/coche.txd", "t"),
                    ("Pack/Leeme.txt", "Pon la carpeta \"Coche\" dentro de modloader.\n"),
                ],
                "Pack/Coche",
            ),
        ];
        for (name, files, named) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, &files);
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
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();

            assert_eq!(sources, vec![named], "{name}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
