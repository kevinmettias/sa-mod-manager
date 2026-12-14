


    #[test]
    fn an_excluded_folder_is_left_out_whichever_operation_would_install_it()
    {
        // `--exclude` matched an operation's root exactly, and an operation a
        // readme sentence planned ("copy the modloader folder") never checked
        // it: excluding the root `dry-install` showed still installed every
        // file. Without the readme, excluding `modloader` left
        // `modloader/CarA` and `modloader/CarB` installing.
        let root = test_root("exclude_whole_folder");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let files = an_excluded_folder_is_left_out_whichever_operation_would_install_it_cases_2();
        let readme = ("readme.txt", "Copy the modloader folder into your GTA San Andreas folder.");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::from(["modloader".to_string()]),
            write_manifest: false,
        };
        for (name, with_readme) in an_excluded_folder_is_left_out_whichever_operation_would_install_it_cases()
        {
            let package = root.join(name);
            let mut entries = files.to_vec();
            if with_readme
            {
                entries.push(readme);
            }
            write_zip_package(&package, &entries);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let plan = build_install_plan(&report, &options);
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            assert!(sources.is_empty(), "{name}: nothing under modloader installs: {sources:?}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }



    /// Cases for `an_excluded_folder_is_left_out_whichever_operation_would_install_it`, declared apart from the logic that reads them.
    fn an_excluded_folder_is_left_out_whichever_operation_would_install_it_cases_2() -> Vec<(&'static str, &'static str)>
    {
        return vec![("modloader/CarA/a.dff", "a"), ("modloader/CarB/b.dff", "b")];
    }

    /// Cases for `an_excluded_folder_is_left_out_whichever_operation_would_install_it`, declared apart from the logic that reads them.
    fn an_excluded_folder_is_left_out_whichever_operation_would_install_it_cases() -> Vec<(&'static str, bool)>
    {
        return vec![("with-readme.zip", true), ("without-readme.zip", false)];
    }

    #[test]
    fn an_exclude_inside_a_root_installed_whole_is_reported()
    {
        // The readme's folder root installs `modloader` whole, so excluding
        // one of the folders `plan` lists inside it cannot take effect; it
        // was dropped without a word and the folder installed anyway.
        let root = test_root("exclude_inside_root");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("pack.zip");
        write_zip_package(
            &package,
            &[
                ("modloader/CarA/a.dff", "a"),
                ("modloader/CarB/b.dff", "b"),
                ("readme.txt", "Copy the modloader folder into your GTA San Andreas folder."),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::from(["modloader/CarB".to_string()]),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.selection_warnings
                .iter()
                .any(|warning| warning.contains("modloader/CarB") && warning.contains("not excluded")),
            "the ignored exclude is reported: {:?}",
            plan.selection_warnings
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_include_naming_nothing_in_the_package_is_reported()
    {
        // Option names keep the package's own folders (`Car Pack v2/...`).
        // `--include Optional/HD` named no folder of it, selected nothing,
        // and said nothing, so an import stored the choice without the option.
        let root = test_root("include_names_nothing");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("pack.zip");
        write_zip_package(
            &package,
            &[
                ("Car Pack v2/Main/modloader/Car/a.dff", "a"),
                ("Car Pack v2/Optional/HD/modloader/CarHD/a.txd", "hd"),
                ("Car Pack v2/Optional/SD/modloader/CarSD/a.txd", "sd"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let plan_with = |include: &str| {
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::from([include.to_string()]),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            return build_install_plan(&report, &options);
        };
        let names_nothing = |plan: &InstallPlan| {
            return plan.selection_warnings.iter().any(|warning| warning.contains("names nothing"));
        };
        let missed = plan_with("Optional/HD");
        assert!(names_nothing(&missed), "the include is reported: {:?}", missed.warnings);
        assert!(
            missed.warnings.iter().any(|warning| warning.contains("Car Pack v2/Optional/HD")),
            "the report names the options there are: {:?}",
            missed.warnings
        );
        let chosen = plan_with("Car Pack v2/Optional/HD");
        assert!(!names_nothing(&chosen), "a real option is not reported: {:?}", chosen.warnings);
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_listing_two_files_inside_a_folder_installs_both()
    {
        // "Copy SilentPatchSA.asi and SilentPatchSA.ini to your game
        // directory" names two files inside `SilentPatch/`. Only top-level
        // files counted as named, so the line parsed as a copy of the .asi
        // alone and narrowed the planned root to it: the plugin's own .ini
        // was never installed.
        let root = test_root("readme_one_file_of_root");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("SilentPatch.zip");
        let payload = [
            ("SilentPatch/SilentPatchSA.asi", "asi"),
            ("SilentPatch/SilentPatchSA.ini", "[SilentPatch]"),
        ];
        let mut entries = payload.to_vec();
        entries.push(("SilentPatch/ReadMe.txt", "Copy SilentPatchSA.asi and SilentPatchSA.ini to your game directory."));
        write_zip_package(&package, &entries);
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
        let files: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert_eq!(files, payload.len(), "the .asi and its .ini both install: {sources:?}");
        assert!(
            plan.operations.iter().all(|operation| operation.target_root == root),
            "both go to the game folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_naming_only_the_plugin_keeps_its_own_config_beside_it()
    {
        // "Copy SilentPatchSA.asi to your game directory" narrowed the planned
        // `SilentPatch` root to the .asi, and the plugin's own SilentPatchSA.ini
        // (its settings, which the analyzer keeps with the plugin) was dropped.
        let root = test_root("readme_plugin_only");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("SilentPatch.zip");
        let payload = [
            ("SilentPatch/SilentPatchSA.asi", "asi"),
            ("SilentPatch/SilentPatchSA.ini", "[SilentPatch]"),
        ];
        let mut entries = payload.to_vec();
        entries.push(("SilentPatch/ReadMe.txt", "Copy SilentPatchSA.asi to your game directory."));
        write_zip_package(&package, &entries);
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
        let files: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert_eq!(files, payload.len(), "the .ini follows its .asi: {sources:?}");
        assert!(
            plan.operations.iter().all(|operation| operation.target_root == root),
            "both go to the game folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_plugin_config_does_not_leave_a_documentation_root_behind()
    {
        // The plugin's .ini sat in `MyAsi/scripts/` beside its .asi, but was
        // also classified into a coarse `MyAsi` ModLoader candidate. Splitting
        // that root around `MyAsi/scripts` left only the readme, which then
        // installed into `modloader/100_<pkg>/` as if it were a mod.
        let root = test_root("plugin_config_doc_root");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("MyAsi.zip");
        write_zip_package(
            &package,
            &[
                ("MyAsi/scripts/MyAsi.asi", "asi"),
                ("MyAsi/scripts/MyAsi.ini", "[MyAsi]"),
                ("MyAsi/notes.txt", "release notes"),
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
        assert_eq!(sources, vec!["MyAsi/scripts"], "only the plugin folder installs");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_quoting_a_folder_by_its_path_installs_that_folder()
    {
        // "Copy the files from the \"Speedo/Extras\" folder" names a folder
        // the package holds, by its path. Only a quoted single name was
        // matched, against a folder's last component, so the path was
        // reported as a folder this package does not contain and the optional
        // folder the readme asked for was never installed.
        let root = test_root("readme_quoted_path");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("Speedo.zip");
        write_zip_package(
            &package,
            &[
                ("Speedo/CLEO/speedo.cs", "script"),
                ("Speedo/Extras/alt.cs", "alt"),
                (
                    "Speedo/readme.txt",
                    "Installation:\nCopy the files from the \"Speedo/Extras\" folder into the CLEO folder of your game.",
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
        assert!(sources.contains(&"Speedo/Extras"), "the quoted folder installs: {sources:?}");
        assert!(
            !plan.warnings.iter().any(|warning| warning.contains("does not contain")),
            "the folder is found: {:?}",
            plan.warnings
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_step_goes_where_its_own_line_says()
    {
        // "2. Copy the \"data\" folder to your GTA SA directory." read its
        // destination from the whole paragraph, where a CLEO folder named by
        // another step (or a "Requires CLEO 4." line) outranked the game
        // folder the line itself names, so `data` and `modloader` were copied
        // into CLEO/. An unquoted step read its payload the same way, taking
        // the folder the first step names. A line that names no destination of
        // its own still reads it from the paragraph ("from the Extras folder"
        // / "into your CLEO folder.").
        let root = test_root("readme_step_target");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let with_data = ["Pack/CLEO/a.cs", "Pack/data/c.dat", "Pack/modloader/PackML/b.dff"];
        for (name, readme, payload) in readme_step_cases(&with_data)
        {
            let package = root.join(name);
            let mut entries: Vec<(&str, &str)> = payload.iter().map(|path| (*path, "payload")).collect();
            entries.push(("Pack/readme.txt", readme));
            write_zip_package(&package, &entries);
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
            let into_cleo: Vec<&str> = plan
                .operations
                .iter()
                .filter(|operation| operation.target_root == root.join("CLEO"))
                .map(|operation| operation.source_root.as_str())
                .collect();
            assert_eq!(into_cleo, vec!["Pack/CLEO"], "{name}: only the CLEO folder goes into CLEO");
            let cleo_elsewhere = plan
                .operations
                .iter()
                .any(|operation| operation.source_root == "Pack/CLEO" && operation.target_root != root.join("CLEO"));
            assert!(!cleo_elsewhere, "{name}: the CLEO folder goes nowhere else");
        }
        let wrapped = root.join("Wrapped.zip");
        write_zip_package(
            &wrapped,
            &[
                ("Pack/Extras/x.cs", "x"),
                ("Pack/Main/m.asi", "m"),
                ("Pack/readme.txt", "How to install:\nCopy the files from the \"Extras\" folder\ninto your CLEO folder."),
            ],
        );
        let report = analyze_package(&wrapped, &root)
            .expect("the test fixture is created before this assertion reads it");
        let extras = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.source.as_deref() == Some("Pack/Extras"))
            .and_then(|instruction| instruction.target.as_deref());
        assert_eq!(extras, Some("CLEO"), "a wrapped destination still applies");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

/// The README forms the fixture parses: zip name, readme text and the package
/// payload it lists.
fn readme_step_cases<'a>(
    with_data: &[&'a str],
) -> Vec<(&'static str, &'static str, Vec<&'a str>)>
{
    return vec![
        (
        "Steps.zip",
        "How to install:\n1. Copy the \"CLEO\" folder to your GTA SA directory.\n2. Copy the \"data\" folder to your GTA SA directory.\n3. Copy the \"modloader\" folder to your GTA SA directory.",
        with_data.to_vec(),
        ),
        (
        "Required.zip",
        "How to install:\nCopy the \"data\" folder to your GTA SA directory.\nRequires CLEO 4.",
        with_data.to_vec(),
        ),
        (
        "Unquoted.zip",
        "How to install:\n1. Copy the CLEO folder to your GTA SA directory.\n2. Copy the modloader folder to your GTA SA directory.",
        ["Pack/CLEO/a.cs", "Pack/modloader/PackML/b.dff"].to_vec(),
        ),
        (
        "Portuguese.zip",
        "Instala\u{e7}\u{e3}o:\nCopie a pasta modloader para a pasta do jogo.\nCopie a pasta CLEO para a pasta do jogo.",
        ["Pack/CLEO/a.cs", "Pack/modloader/PackML/b.dff"].to_vec(),
        ),
        (
        "Spanish.zip",
        "Instalacion:\nCopia la carpeta CLEO en la carpeta del juego.\nCopia la carpeta data en la carpeta del juego.",
        with_data.to_vec(),
        ),
    ];
}

    #[test]
    fn a_readme_sentence_wrapped_before_its_destination_keeps_it()
    {
        // "Copy the files from the \"data\" folder" / "to your modloader
        // folder." is one sentence wrapped before its destination. Only a line
        // ending in a connector ("… folder to") was joined to the next, so the
        // destination was read from the paragraph, where the CLEO step beside
        // it won: the data folder was copied into CLEO/. A finished sentence
        // followed by one that starts with "To" is still two sentences.
        let root = test_root("readme_wrapped_destination");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("Wrapped.zip");
        write_zip_package(
            &package,
            &[
                ("Pack/data/x.dat", "x"),
                ("Pack/CLEO/a.cs", "a"),
                (
                    "Pack/readme.txt",
                    "Installation:\nCopy the files from the \"data\" folder\nto your modloader folder.\nCopy the \"CLEO\" folder to your game folder.\nTo uninstall, delete them.",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let target_of = |source: &str| {
            return report
                .readme_instructions
                .iter()
                .find(|instruction| instruction.source.as_deref() == Some(source))
                .and_then(|instruction| instruction.target.clone());
        };
        assert_eq!(target_of("Pack/data").as_deref(), Some("modloader"), "the wrapped destination applies");
        assert_eq!(target_of("Pack/CLEO").as_deref(), Some("CLEO"), "the next step keeps its own");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_loose_modloader_data_file_installs_into_the_mods_loader_folder()
    {
        // A handling mod ships a bare `handling.cfg`. ModLoader's std.data
        // reads it by name anywhere in a mod folder, as std.stream reads a
        // loose .dff, but no rule recognised a loose data file: the package
        // was left as a manual placement and installed nothing.
        let root = test_root("loose_data_file");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("Realistic Handling.zip");
        write_zip_package(
            &package,
            &[
                ("Realistic Handling/handling.cfg", "; handling"),
                ("Realistic Handling/vehicles.ide", "cars"),
                (
                    "Realistic Handling/readme.txt",
                    "Replace handling.cfg in your GTA SA data folder with the one included.",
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
        let loader = root.join("modloader");
        let installed = plan
            .operations
            .iter()
            .any(|operation| operation.source_root == "Realistic Handling" && operation.target_root.starts_with(&loader));
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert!(installed, "the data files go to the mod's ModLoader folder: {sources:?}");
        assert!(report.manual_payloads.is_empty(), "nothing is left to place by hand");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
