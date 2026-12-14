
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
