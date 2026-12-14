    #[test]
    fn a_readme_step_offered_as_a_choice_is_not_installed_by_default()
    {
        // "If you want the night version, copy the Night folder" and
        // "Optionally, copy the Night folder" offer a choice. The first was
        // read as an optional-content note about the main folder, so the night
        // folder dropped out of the plan without being offered; the second
        // was not read as optional at all, and the night texture was installed
        // over the main one by default. A "(Optional)" step was taken for a
        // section heading and never read as a step.
        let root = test_root("readme_offered_choice");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let lines = [
            "If you want the night version, copy the \"Night\" folder to your modloader folder too.",
            "Optionally, copy the \"Night\" folder to your modloader folder.",
            "2. (Optional) Copy the \"Night\" folder to your modloader folder.",
        ];
        for (index, line) in lines.iter().enumerate()
        {
            let package = root.join(format!("Choice{index}.zip"));
            let readme = format!("Installation:\nCopy the \"Main\" folder to your modloader folder.\n{line}\n");
            write_zip_package(
                &package,
                &[
                    ("Pack/Main/car.dff", "main dff"),
                    ("Pack/Main/car.txd", "main txd"),
                    ("Pack/Night/car.txd", "night txd"),
                    ("Pack/readme.txt", readme.as_str()),
                ],
            );
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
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
            let installs_night = |plan: &InstallPlan| {
                return plan.operations.iter().any(|operation| operation.source_root == "Pack/Night");
            };
            let plan = plan_with(BTreeSet::new());
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            assert!(!installs_night(&plan), "{line}: the choice is not installed by default: {sources:?}");
            assert!(
                !sources.iter().any(|source| source.to_ascii_lowercase().ends_with("readme.txt")),
                "{line}: the readme beside the choice is not installed: {sources:?}"
            );
            assert!(
                report.conditional_sources.iter().any(|source| source == "Pack/Night"),
                "{line}: the choice is offered: {:?}",
                report.conditional_sources
            );
            let chosen = plan_with(["Pack/Night".to_string()].into_iter().collect());
            assert!(installs_night(&chosen), "{line}: including the choice installs it");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_beside_folders_split_apart_is_not_installed()
    {
        // A package root holding CLEO/, data/ and modloader/ is split into the
        // folders each placement needs. Its readme was split out with them and
        // installed into the package's ModLoader folder as if it were payload.
        let root = test_root("readme_split_child");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("Split.zip");
        write_zip_package(
            &package,
            &[
                ("Pack/CLEO/a.cs", "a"),
                ("Pack/data/c.dat", "c"),
                ("Pack/modloader/PackML/b.dff", "b"),
                (
                    "Pack/readme.txt",
                    "How to install:\n1. Copy the CLEO folder to your GTA SA directory.\n2. Copy the modloader folder to your GTA SA directory.",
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
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert!(
            !sources.iter().any(|source| source.to_ascii_lowercase().ends_with("readme.txt")),
            "the readme is not installed: {sources:?}"
        );
        assert!(sources.contains(&"Pack/data"), "the payload folders still install: {sources:?}");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_enb_preset_installs_its_enbseries_folder()
    {
        // ENB reads its shaders and per-weather settings from an `enbseries`
        // folder beside the game executable. The root files of a preset were
        // installed, but the folder fell to manual placement (and a shader in
        // it named like a root file would have been flattened onto the root),
        // so the preset ran without its effects.
        let root = test_root("enb_folder");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("Enb.zip");
        write_zip_package(
            &package,
            &[
                ("ENB/enbseries.ini", "[a]"),
                ("ENB/enblocal.ini", "[b]"),
                ("ENB/enbseries/effect.fx", "fx"),
                ("ENB/enbseries/enbeffect.fx", "fx"),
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
        let placements: Vec<_> = plan
            .operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect();
        let folder = plan
            .operations
            .iter()
            .find(|operation| operation.target_root == root.join("enbseries"));
        let shaders = ["effect.fx", "enbeffect.fx"];
        assert_eq!(folder.map(|operation| operation.file_count), Some(shaders.len()), "{placements:?}");
        assert!(
            !plan.operations.iter().any(|operation| operation.source_root.ends_with("enbseries/enbeffect.fx")),
            "the folder's shaders stay in it: {placements:?}"
        );
        assert!(
            !report.manual_payloads.iter().any(|payload| payload.path.contains("enbseries/")),
            "nothing is left to place by hand: {:?}",
            report.manual_payloads
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_offering_a_method_without_modloader_keeps_the_modloader_one()
    {
        // "Copy the folder from \"With ModLoader\" into modloader, or use IMG
        // Tool with the files in \"Without ModLoader\"" offers two methods.
        // "without modloader" was read as the readme ruling ModLoader out, so
        // every candidate lost its ModLoader target: the IMG files were then
        // planned loose into the game folder itself, where nothing reads them.
        // Said with no other mention of ModLoader, it still rules it out.
        let root = test_root("without_modloader_alternative");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let analyze = |name: &str, readme: &str| {
            let package = root.join(name);
            write_zip_package(
                &package,
                &[
                    ("With ModLoader/Better Infernus/infernus.dff", "dff"),
                    ("With ModLoader/Better Infernus/infernus.txd", "txd"),
                    ("Without ModLoader/models/infernus.dff", "dff"),
                    ("Without ModLoader/models/infernus.txd", "txd"),
                    ("readme.txt", readme),
                ],
            );
            return analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
        };
        let is_vetoed = |report: &PackageReport| {
            return report
                .install_candidates
                .iter()
                .any(|candidate| candidate.target_strategy.contains("vetoed"));
        };

        let report = analyze(
            "Alternatives.zip",
            "Installation: copy the folder from \"With ModLoader\" into modloader, or use IMG Tool with the files in \"Without ModLoader\".\n",
        );
        assert!(!is_vetoed(&report), "both methods are offered");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: ["Without ModLoader/models".to_string()].into_iter().collect(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            !plan.operations.iter().any(|operation| operation.target_root == root),
            "the IMG files are not dropped loose into the game folder"
        );

        let report = analyze("Direct.zip", "This version works without ModLoader. Copy models into your game folder.\n");
        assert!(is_vetoed(&report), "without any other mention the loader is ruled out");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_naming_the_scripts_folder_places_the_plugin_there()
    {
        // San Andreas' ASI loaders read plugins from the game folder and from
        // `scripts/`. "Copy SkyGfx.asi to the scripts folder" resolved its
        // target through the adapter, whose San Andreas `scripts` placement
        // was the game folder itself, so the plugin and its ini landed beside
        // gta_sa.exe. A copy already in `scripts/` then loaded twice.
        let root = test_root("readme_scripts_folder");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("SkyGfx.zip");
        write_zip_package(
            &package,
            &[
                ("Pack/SkyGfx.asi", "asi"),
                ("Pack/SkyGfx.ini", "ini"),
                ("Pack/readme.txt", "Put SkyGfx.asi and SkyGfx.ini in the scripts folder.\n"),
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
        let targets: Vec<String> = plan
            .operations
            .iter()
            .map(|operation| format!("{} -> {}", operation.source_root, operation.target_root.display()))
            .collect();
        assert!(!plan.operations.is_empty(), "the plugin is planned");
        assert!(
            plan.operations.iter().all(|operation| operation.target_root == root.join("scripts")),
            "the plugin and its ini go to scripts/: {targets:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_step_installing_a_runtime_the_package_lacks_is_a_requirement()
    {
        // "1. Install Ultimate ASI Loader into your game folder. 2. Copy
        // MyMod.asi into the scripts folder." The first step names no
        // package content, so the whole package became its source: the
        // plugin was planned where the loader goes, and that plan outranked
        // the second step, which places the plugin.
        let root = test_root("readme_runtime_step");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("MyMod.zip");
        write_zip_package(
            &package,
            &[
                ("Pack/MyMod.asi", "asi"),
                (
                    "Pack/readme.txt",
                    "1. Install Ultimate ASI Loader (dinput8.dll) into your game folder.\n2. Copy MyMod.asi into the scripts folder.\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Requires && instruction.target.as_deref() == Some("ASI Loader")
            }),
            "the loader step is a requirement"
        );
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let targets: Vec<String> = plan
            .operations
            .iter()
            .map(|operation| format!("{} -> {}", operation.source_root, operation.target_root.display()))
            .collect();
        assert!(
            plan.operations.iter().any(|operation| operation.target_root == root.join("scripts")),
            "the plugin goes where its own step places it: {targets:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_build_for_the_games_own_bitness_installs_without_a_choice()
    {
        // A plugin shipped as `x86/` and `x64/` builds was one open choice:
        // nothing installed until the user picked the build, though only
        // one can run in the game. The build matching the game's executable
        // now installs; the other stays an offered option.
        let root = test_root("architecture_builds");
        for (executable, own, other) in [("gta_sa.exe", "x86", "x64"), ("GTA5.exe", "x64", "x86")]
        {
            let game = root.join(executable);
            fs::create_dir_all(&game).expect("the test fixture is created before this assertion reads it");
            fs::write(game.join(executable), b"exe").expect("the test fixture is created before this assertion reads it");
            let package = root.join(format!("{executable}.zip"));
            write_zip_package(
                &package,
                &[("Pack/x86/MyMod.asi", "32-bit"), ("Pack/x64/MyMod.asi", "64-bit")],
            );
            let report = analyze_package(&package, &game)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: game.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            assert_eq!(sources, vec![format!("Pack/{own}").as_str()], "{executable}: its own build installs");
            assert!(
                report.option_groups.contains(&format!("Pack/{other}")),
                "{executable}: the other build is still offered: {:?}",
                report.option_groups
            );
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_russian_readme_places_the_files_it_names()
    {
        // Russian readmes are read in their own code page, but install verbs
        // were known only transliterated ("skopiruyte"). "Скопируйте папку
        // Машина в папку modloader" was not read: the whole wrapper was
        // installed, and with a script the readme went into CLEO beside it.
        let root = test_root("russian_readmes");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            (
                "car.zip",
                vec![
                    ("Pack/Машина/car.dff", "d"),
                    ("Pack/Машина/car.txd", "t"),
                    ("Pack/Readme.txt", "Установка:\nСкопируйте папку \"Машина\" в папку modloader.\n"),
                ],
                "Pack/Машина",
            ),
            (
                "script.zip",
                vec![("Pack/Script.cs", "cs"), ("Pack/Readme.txt", "Переместите файл Script.cs в папку CLEO.\n")],
                "Pack/Script.cs",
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

    #[test]
    fn sibling_folders_holding_the_same_files_are_a_choice()
    {
        // `Pack/Chrome/wheels.dff` beside `Pack/Black/wheels.dff` are two
        // versions of one model. Only folders whose names marked a variant
        // (`Option`, `2K`/`4K`, `x86`/`x64`) were a choice; these installed
        // together into one ModLoader folder, where both copies load and which
        // one shows is chance. A readme's "copy Chrome or Black" picked
        // Chrome without offering Black. Folders that only share a readme, or
        // a data file ModLoader merges, are not versions of each other.
        let root = test_root("identical_sibling_folders");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            (
                "wheels.zip",
                vec![("Pack/Chrome/wheels.dff", "a"), ("Pack/Black/wheels.dff", "b"), ("Pack/body.dff", "c")],
                vec!["Pack/Black", "Pack/Chrome"],
            ),
            (
                "cars.zip",
                vec![
                    ("Pack/CarA/a.dff", "a"),
                    ("Pack/CarA/readme.txt", "car a"),
                    ("Pack/CarB/b.dff", "b"),
                    ("Pack/CarB/readme.txt", "car b"),
                ],
                Vec::new(),
            ),
            (
                "handling.zip",
                vec![("Pack/Sport/handling.cfg", "s"), ("Pack/Drift/handling.cfg", "d")],
                Vec::new(),
            ),
        ];
        for (name, files, choice) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, &files);

            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");

            let options: Vec<&str> = report.option_groups.iter().map(String::as_str).collect();
            assert_eq!(options, choice, "{name}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
