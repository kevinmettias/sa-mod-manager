
    #[test]
    fn changelog_prose_is_not_an_install_instruction()
    {
        let root = test_root("changelog_instructions");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("loader.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Installation:\nExtract the \"Loader\" folder to your game directory.\n",
                ),
                (
                    "CHANGELOG.md",
                    "* CLEO files aren't copied and pasted anymore, they're injected into CLEO.asi searches\n",
                ),
                ("Loader/loader.asi", "asi"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| !instruction.source_readme.to_ascii_lowercase().contains("changelog")),
            "a changelog's fixed/copied lines are not install steps"
        );
        assert!(
            report
                .readme_instructions
                .iter()
                .any(|instruction| instruction.source_readme.contains("README")),
            "the real readme still contributes"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_modloader_asi_is_a_bootstrap_root_not_loader_content()
    {
        let root = test_root("loader_asi_root");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("loader.zip");
        write_zip_package(
            &package,
            &[
                ("modloader.asi", "asi"),
                ("modloader/.data/config.txt", "data"),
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
        let loader = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("modloader.asi"))
            .expect("the loader ASI is planned");
        assert_eq!(
            loader.target_root, root,
            "an ASI loader must find the ModLoader ASI at the game root"
        );
        assert!(
            plan.operations.iter().all(|operation| {
                !operation.source_root.eq_ignore_ascii_case("modloader.asi")
                    || !operation.target_root.starts_with(root.join("modloader"))
            }),
            "the loader itself is never installed inside its own loader folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn loader_usage_prose_is_not_an_install_instruction()
    {
        let root = test_root("loader_usage");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("loader.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Mod Loader is an ASI Plugin that adds an easy way to install and uninstall your modifications.\n\
                     The usage is simple, you just have to create one or more folders inside modloader directory and then drop the mod contents there.\n\
                     To install a mod in Mod Loader, just extract the contents of the mod into a folder inside modloader directory.\n\
                     Then just extract modloader.asi and modloader folder into your game directory.\n",
                ),
                ("modloader.asi", "asi"),
                ("modloader/.data/config.txt", "data"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let usage = report
            .readme_instructions
            .iter()
            .filter(|instruction| {
                let text = instruction.text.to_ascii_lowercase();
                text.contains("install and uninstall")
                    || text.contains("usage is simple")
                    || text.contains("install a mod in")
            })
            .count();
        assert_eq!(usage, 0, "usage prose teaches installing other mods");
        let real = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("then just extract"))
            .expect("the real placement sentence still parses");
        assert_eq!(
            real.target.as_deref(),
            Some("modloader"),
            "the folder keeps its name under the game root; a bare . would flatten it"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }




    #[test]
    fn a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder()
    {
        let root = test_root("multi_folder_drag_drop");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("hd.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Drag and drop \"models,anim,data\" folders into your GTA SA directory.
",
                ),
                ("models/ped.dff", "model"),
                ("anim/ped.ifp", "anim"),
                ("data/ped.dat", "data"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let drag: Vec<_> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.text.to_ascii_lowercase().contains("drag and drop"))
            .collect();
        assert_eq!(drag.len(), SAMPLE_THREE, "one instruction per named folder");
        let pairs: Vec<(Option<&str>, Option<&str>)> = drag
            .iter()
            .map(|instruction| (instruction.source.as_deref(), instruction.target.as_deref()))
            .collect();
        for folder in a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases()
        {
            assert!(
                pairs.contains(&(Some(folder), Some(folder))),
                "{folder} keeps its own name under the game root: {pairs:?}"
            );
        }
        for instruction in &drag
        {
            assert!(
                instruction.confidence >= crate::settings::readme_auto_confidence(),
                "a resolved folder is applied: {}",
                instruction.confidence
            );
        }
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        // GTA SA: asset folders live in the package's ModLoader tree.
        let loader = root
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        for folder in a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases_2()
        {
            assert!(
                plan.operations
                    .iter()
                    .any(|operation| operation.source_root == folder
                        && operation.target_root == loader.join(folder)),
                "{folder} installs under its own name in the loader tree: {:?}",
                plan.operations
                    .iter()
                    .map(|operation| (&operation.source_root, &operation.target_root))
                    .collect::<Vec<_>>()
            );
        }
        assert!(
            plan.operations
                .iter()
                .all(|operation| operation.target_root != root.join("data")
                    || operation.source_root == "data"),
            "models is never sent into data"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }



    /// Cases for `a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder`, declared apart from the logic that reads them.
    fn a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases() -> Vec<&'static str>
    {
        return vec!["models", "anim", "data"];
    }

    /// Cases for `a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder`, declared apart from the logic that reads them.
    fn a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases_2() -> Vec<&'static str>
    {
        return vec!["models", "anim", "data"];
    }
    #[test]
    fn a_multi_folder_line_with_a_missing_folder_stays_for_review()
    {
        let root = test_root("multi_folder_missing");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("hd.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Drag and drop \"models,anim,data\" folders into your GTA SA directory.
",
                ),
                ("models/ped.dff", "model"),
                ("data/ped.dat", "data"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let drag = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("drag and drop"))
            .expect("the sentence is recorded for review");
        assert!(
            drag.source.is_none() && drag.target.is_none(),
            "a partial list is not applied as a guess"
        );
        assert!(
            drag.confidence < crate::settings::readme_auto_confidence(),
            "the line is not auto-applied: {}",
            drag.confidence
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_run_installer_line_is_not_a_copy_instruction()
    {
        let root = test_root("run_installer_line");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("ehi.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Installation:\nRun the \"INSTALL - EHI.bat\" file located in the root game folder.\n",
                ),
                ("Mod/map.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| !instruction.text.to_ascii_lowercase().contains(".bat")),
            "running an installer script is a manual step, not a copy"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_loaders_own_ini_beside_its_runtime_keeps_the_distribution_global()
    {
        // ModLoader's config sits loose in `modloader/` beside `.data`. A
        // package carrying it is still the loader's own tree: sandboxing it
        // moved `.data/plugins` into `modloader/100_<pkg>/`, where the loader
        // never looks, so no ModLoader mod would load at all.
        let root = test_root("loader_dist_with_ini");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("modloader_0.3.9.zip");
        write_zip_package(
            &package,
            &[
                ("modloader.asi", "asi"),
                ("modloader/modloader.ini", "[Config]"),
                ("modloader/.data/plugins/std.asi.dll", "plugin"),
                ("modloader/.data/plugins/gta3/std.data.dll", "plugin"),
                ("modloader/.profiles", ""),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let sandboxed: Vec<&str> = report
            .install_candidates
            .iter()
            .map(|candidate| candidate.source_root.as_str())
            .filter(|source| source.to_ascii_lowercase().starts_with("modloader/"))
            .collect();
        assert!(sandboxed.is_empty(), "the loader's own files are not a mod: {sandboxed:?}");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let tree = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("modloader"))
            .expect("one runtime tree");
        assert_eq!(
            tree.target_root,
            root.join("modloader"),
            "the plugins land in modloader/.data, where the loader reads them"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_pack_bundling_the_loader_with_a_mod_still_sandboxes_the_mod()
    {
        let root = test_root("loader_bundle_with_mod");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("bundle.zip");
        write_zip_package(
            &package,
            &[
                ("modloader.asi", "asi"),
                ("modloader/.data/plugins/std.asi.dll", "plugin"),
                ("modloader/Better Cars/infernus.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .install_candidates
                .iter()
                .all(|candidate| candidate.target_strategy != "loader root"),
            "a mod folder means this is not a bare loader distribution"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_wrapped_saints_row_mods_tree_still_lands_in_mods()
    {
        // Archives often wrap their tree in a folder named after the release.
        // Only a top-level `Mods/` was recognised, so `<wrapper>/Mods/<mod>`
        // was classified as loose overrides and installed into the game
        // folder itself, where the Juiced patch never finds a mod.
        let root = test_root("sr2_wrapped_mods");
        fs::write(root.join("SR2_pc.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("wrapped.zip");
        write_zip_package(
            &package,
            &[
                ("SrWrap v1.2/Mods/WrapMod/items.xtbl", "<table/>"),
                ("SrWrap v1.2/Mods/WrapMod/weapons.xtbl", "<table/>"),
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
        let targets: Vec<(&str, &Path)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.as_str(), operation.target_root.as_path()))
            .collect();
        let expected = root.join("Mods").join("WrapMod");
        assert_eq!(
            targets,
            vec![("SrWrap v1.2/Mods/WrapMod", expected.as_path())],
            "the mod keeps its Mods/<mod> folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_wrapped_gta_v_scripts_folder_still_lands_in_scripts()
    {
        // Only a top-level `scripts/` was recognised. Wrapped in a folder
        // named after the release, the tree fell to the wrapper fallback, was
        // called ModLoader content (which GTA V does not have) and installed
        // as `<game>/Cool Script v2/`, where no script hook loads it.
        let root = test_root("gtav_wrapped_scripts");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("script.zip");
        let files = [
            ("Cool Script v2/scripts/CoolScript.dll", "dll"),
            ("Cool Script v2/scripts/CoolScript/data.xml", "<x/>"),
        ];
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
        let targets: Vec<(&str, &Path, usize)> = plan
            .operations
            .iter()
            .map(|operation| {
                return (
                    operation.source_root.as_str(),
                    operation.target_root.as_path(),
                    operation.file_count,
                );
            })
            .collect();
        let expected = root.join("scripts");
        assert_eq!(
            targets,
            vec![("Cool Script v2/scripts", expected.as_path(), files.len())],
            "the scripts land where the script hook loads them"
        );
        // A root always spelled `scripts` named none of a `Scripts/` folder's
        // files: the preview counted nothing, and a case-sensitive file system
        // would copy nothing.
        let capitalised = root.join("capitalised.zip");
        write_zip_package(&capitalised, &[("Scripts/CoolScript.dll", "dll")]);
        let report = analyze_package(&capitalised, &root)
            .expect("the test fixture is created before this assertion reads it");
        let plan = build_install_plan(&report, &options);
        let counts: Vec<(&str, usize)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.as_str(), operation.file_count))
            .collect();
        assert_eq!(counts, vec![("Scripts", 1)], "the root names the package's own folder");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
