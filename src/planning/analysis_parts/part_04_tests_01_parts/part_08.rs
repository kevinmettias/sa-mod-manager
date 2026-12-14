
    #[test]
    fn a_step_a_readme_offers_is_offered_in_every_readme_language()
    {
        // "If you want, copy the Night folder" and "(Optional) Copy the Night
        // folder" offer the folder instead of installing it. The phrases were
        // English only: once Portuguese, Spanish and Russian install steps
        // were read, "Se quiser, coloque a pasta Night ...", "Si quieres, pon
        // la carpeta Night ..." and "(Необязательно) скопируйте папку Night
        // ..." installed the extra beside the main folder.
        let root = test_root("offered_steps_languages");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let readmes = [
            ("pt.zip", "Coloque a pasta Main na pasta modloader.\nSe quiser, coloque a pasta Night na pasta modloader.\n"),
            ("es.zip", "Pon la carpeta Main en modloader.\nSi quieres, pon la carpeta Night en modloader.\n"),
            ("ru.zip", "Скопируйте папку Main в modloader.\nПо желанию скопируйте папку Night в modloader.\n"),
            ("pt_opt.zip", "Coloque a pasta Main na pasta modloader.\n(Opcional) Coloque a pasta Night na pasta modloader.\n"),
            ("ru_opt.zip", "Скопируйте папку Main в modloader.\n(Необязательно) скопируйте папку Night в modloader.\n"),
        ];
        for (name, readme) in readmes
        {
            let package = root.join(name);
            write_zip_package(
                &package,
                &[("Pack/readme.txt", readme), ("Pack/Main/road.dff", "m"), ("Pack/Night/lamp.dff", "n")],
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

            assert_eq!(sources, vec!["Pack/Main"], "{name}: the offered folder is not installed");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_that_rejects_modloader_is_heeded_in_every_readme_language()
    {
        // "not compatible with ModLoader" and "do not use ModLoader" place a
        // package in the game tree instead of a ModLoader folder, but the
        // phrases were English only. "não é compatível com o ModLoader", "no
        // es compatible con ModLoader" and "не совместим с ModLoader" left the
        // package in modloader/, which its author said it does not work from.
        let root = test_root("modloader_veto_languages");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let readmes = [
            ("pt.zip", "Extraia os arquivos na pasta do GTA SA (não é compatível com o ModLoader).\n"),
            ("es.zip", "Extrae los archivos en la carpeta del GTA SA (no es compatible con ModLoader).\n"),
            ("ru.zip", "Распакуйте файлы в папку с игрой (не совместим с ModLoader).\n"),
        ];
        for (name, readme) in readmes
        {
            let package = root.join(name);
            write_zip_package(
                &package,
                &[
                    ("Readme.txt", readme),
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

            assert!(!strategies.is_empty(), "{name}: the payload is planned");
            assert!(
                strategies.iter().all(|strategy| !strategy.contains("modloader")),
                "{name}: the readme veto removes every loader root: {strategies:?}"
            );
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_cleo_plugin_goes_where_the_installed_cleo_loads_it()
    {
        // `.cleo` plugins always went to CLEO/cleo_plugins, CLEO 5's folder.
        // CLEO 4 loads plugins only from CLEO/ itself, so on a CLEO 4 game the
        // plugin never loaded and every script needing it failed. CLEO 5
        // still reads CLEO/ as its legacy location, but keeps cleo_plugins
        // as its own; a game without CLEO yet gets CLEO 5's layout.
        let cases = [
            ("cleo4", vec!["CLEO.asi", "CLEO/cleo_text/x.fxt"], vec!["CLEO"]),
            ("cleo5", vec!["cleo.asi", "CLEO/cleo_plugins/SA.Math.cleo"], vec!["CLEO", "cleo_plugins"]),
            ("none", Vec::new(), vec!["CLEO", "cleo_plugins"]),
        ];
        for (name, installed, expected) in cases
        {
            let root = test_root(&format!("cleo_plugin_target_{name}"));
            fs::write(root.join("gta_sa.exe"), b"exe")
                .expect("the test fixture is created before this assertion reads it");
            for file in installed
            {
                let path = root.join(file);
                fs::create_dir_all(path.parent().expect("a fixture file has a folder"))
                    .expect("the test fixture is created before this assertion reads it");
                fs::write(&path, b"installed").expect("the test fixture is created before this assertion reads it");
            }
            let package = root.join("plugin.zip");
            write_zip_package(&package, &[("IniFiles.cleo", "plugin")]);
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
            let expected_target = expected.iter().fold(root.clone(), |path, part| path.join(part));

            assert_eq!(targets, vec![expected_target], "{name}");
            fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        }
    }

    #[test]
    fn a_step_naming_two_files_installs_both()
    {
        // "Put bmyst.dff and bmyst.txd in gta3.img" and "Replace infernus.dff
        // and infernus.txd" name two files, but a step whose target the list
        // reader could not place fell back to one instruction for its first
        // file, and the plan narrowed the install to it: the model went in
        // without its texture.
        let root = test_root("step_naming_two_files");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            (
                "skin.zip",
                "Skin/readme.txt",
                "Put bmyst.dff and bmyst.txd in gta3.img using IMG Tool.\n",
                ["Skin/bmyst.dff", "Skin/bmyst.txd"],
            ),
            (
                "car.zip",
                "Infernus/readme.txt",
                "Installation:\n1. Open gta3.img with IMG Tool 2.0\n2. Replace infernus.dff and infernus.txd\n3. Rebuild the archive\n",
                ["Infernus/infernus.dff", "Infernus/infernus.txd"],
            ),
        ];
        for (name, readme_path, readme, files) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, &[(readme_path, readme), (files[0], "d"), (files[1], "t")]);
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
            let mut sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            sources.sort_unstable();

            assert_eq!(sources, files.to_vec(), "{name}: both files install");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_cleo_distribution_keeps_its_own_plugin_layout()
    {
        // CLEO 4 itself ships its plugins as `cleo/IniFiles.cleo`, but every
        // `.cleo` was sent to CLEO/cleo_plugins, CLEO 5's folder: installed on
        // a game without CLEO, CLEO 4 then never loaded its own plugins. And on
        // a CLEO 4 game the rule for that game moved CLEO 5's own plugins out
        // of cleo_plugins, though the package replaces that CLEO with CLEO 5.
        let cases = [
            (
                "cleo4_on_none",
                Vec::new(),
                vec![("CLEO.asi", "cleo4"), ("cleo/IniFiles.cleo", "p"), ("cleo/IntOperations.cleo", "p")],
                ("cleo/IniFiles.cleo", vec!["CLEO", "IniFiles.cleo"]),
            ),
            (
                "cleo5_on_cleo4",
                vec!["CLEO.asi", "CLEO/cleo_text/x.fxt"],
                vec![("cleo.asi", "cleo5"), ("cleo/cleo_plugins/SA.IniFiles.cleo", "p"), ("cleo/.cleo_config.ini", "c")],
                ("cleo/cleo_plugins/SA.IniFiles.cleo", vec!["CLEO", "cleo_plugins", "SA.IniFiles.cleo"]),
            ),
        ];
        for (name, installed, package_files, (plugin, expected)) in cases
        {
            let root = test_root(&format!("cleo_distribution_{name}"));
            fs::write(root.join("gta_sa.exe"), b"exe")
                .expect("the test fixture is created before this assertion reads it");
            for file in installed
            {
                let path = root.join(file);
                fs::create_dir_all(path.parent().expect("a fixture file has a folder"))
                    .expect("the test fixture is created before this assertion reads it");
                fs::write(&path, b"installed").expect("the test fixture is created before this assertion reads it");
            }
            let package = root.join("cleo.zip");
            write_zip_package(&package, &package_files);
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
            let landed: Vec<PathBuf> = plan
                .operations
                .iter()
                .filter_map(|operation| {
                    let source = operation.source_root.trim_end_matches('/');
                    let relative = if plugin == source
                    {
                        plugin.rsplit('/').next()
                    }
                    else
                    {
                        plugin.strip_prefix(&format!("{source}/"))
                    };
                    return relative.map(|relative| operation.target_root.join(relative));
                })
                .collect();
            let expected_path = expected.iter().fold(root.clone(), |path, part| path.join(part));

            assert_eq!(landed, vec![expected_path], "{name}");
            fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        }
    }
