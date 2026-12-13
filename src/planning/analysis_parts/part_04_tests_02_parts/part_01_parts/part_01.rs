/// Fixture values: the analysis under judgment is what these name.
const SAMPLE_LEVELS_02: usize = 5;
const SAMPLE_TWO_02: usize = 2;
const SAMPLE_THREE_02: usize = 3;

    #[test]
    fn declared_metadata_is_read_from_the_package()
    {
        let root = test_root("package_metadata");
        let package = root.join("metadata.zip");
        write_zip_package(
            &package,
            &[
                (
                    "fabric.mod.json",
                    r#"{"id":"examplemod","name":"Example","version":"1.2.3",
                        "depends":{"fabric-api":"*"},"breaks":{"badmod":"*"}}"#,
                ),
                ("example/data.txt", "payload"),
            ],
        );

        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert_eq!(report.package_metadata.len(), 1);
        let metadata = &report.package_metadata[0];
        assert_eq!(metadata.id.as_deref(), Some("examplemod"));
        assert_eq!(metadata.version.as_deref(), Some("1.2.3")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert!(
            metadata
                .dependencies
                .iter()
                .any(|dependency| dependency.id == "fabric-api" && dependency.kind == "requires")
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn uncovered_archive_assets_are_reported_as_manual_payloads()
    {
        let root = test_root("manual_payloads");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("img.zip");
        write_zip_package(
            &package,
            &[
                ("radar.img", "img"),
                ("plugins/NoCursorEscape.asi", "asi"),
                ("README.txt", "Drop the img into the game."),
            ],
        );

        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");

        assert_eq!(report.manual_payloads.len(), 1);
        assert_eq!(report.manual_payloads[0].path, "radar.img");
        assert_eq!(report.manual_payloads[0].tool, "OpenIV");
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn gta_iv_update_overlay_archives_install_instead_of_waiting_for_openiv()
    {
        // Fusion Fix ships its own archives under update/; reporting them as
        // OpenIV steps left every profile with a half-installed Fusion Fix.
        let root = test_root("update_overlay");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("fusionfix.zip");
        write_zip_package(
            &package,
            &[
                ("plugins/GTAIV.EFLC.FusionFix.asi", "asi"),
                ("update/common/data/hud.dat", "dat"),
                ("update/GTAIV.EFLC.FusionFix/GTAIV.EFLC.FusionFix.img", "img"),
                ("update/GTAIV.EFLC.FusionFix/IV/GTAIV.FusionFix.img", "img"),
                ("update/pc/textures/skydome.wtd", "wtd"),
                ("update/Fixes/Install.oiv", "oiv"),
            ],
        );

        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        let manual: Vec<&str> = report
            .manual_payloads
            .iter()
            .map(|payload| payload.path.as_str())
            .collect();
        assert_eq!(
            manual,
            vec!["update/Fixes/Install.oiv"],
            "only the OpenIV package is a tool step"
        );

        let options = crate::prelude::CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let target_of = |source: &str| {
            return plan
                .operations
                .iter()
                .find(|operation| operation.source_root == source)
                .map(|operation| (operation.target_root.clone(), operation.target_kind));
        };
        let sources: Vec<&str> = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect();
        let update = root.join("update");
        assert_eq!(
            target_of("update/GTAIV.EFLC.FusionFix"),
            Some((
                update.join("GTAIV.EFLC.FusionFix"),
                crate::prelude::TargetKind::DirectManaged
            )),
            "Fusion Fix's archives land in its update/ folder: {sources:?}"
        );
        assert_eq!(
            target_of("update/pc/textures"),
            Some((
                update.join("pc").join("textures"),
                crate::prelude::TargetKind::DirectManaged
            )),
            "a loose texture keeps its update/pc/textures path"
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_vulkan_runtime_beside_a_d3d9_proxy_is_a_bootstrap_step()
    {
        // Fusion Fix ships vulkan.dll beside its d3d9.dll; the proxy loads it
        // from the game root. It was reported as an unplaceable manual file.
        let root = test_root("vulkan_runtime");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("proxy.zip");
        write_zip_package(
            &package,
            &[
                ("d3d9.dll", "proxy"),
                ("vulkan.dll", "runtime"),
                ("plugins/GTAIV.EFLC.FusionFix.asi", "asi"),
            ],
        );

        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert!(
            report.manual_payloads.is_empty(),
            "the runtime is placed, not left as a manual step"
        );
        let options = crate::prelude::CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let vulkan = plan
            .operations
            .iter()
            .find(|operation| operation.source_root == "vulkan.dll")
            .fixture("the runtime has an install operation");
        assert_eq!(vulkan.target_kind, crate::prelude::TargetKind::Bootstrap);
        assert_eq!(vulkan.target_root, root);
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }


    #[test]
    fn xlive_and_dxgi_proxies_are_bootstrap_steps()
    {
        // A proxy the executable loads is the runtime layer, installed only as
        // a bootstrap step. XLiveLess replaces GTA IV's `xlive.dll`, and
        // ReShade for DirectX 10-12 games is `dxgi.dll`; neither was listed
        // (only `xliveless.dll` and ENB's `d3d11.dll` were), so a run copied
        // them as ordinary mod files and its cleanup took them away again.
        for (exe, proxy) in xlive_and_dxgi_proxies_are_bootstrap_steps_cases()
        {
            let root = test_root(&format!("proxy_{proxy}"));
            fs::write(root.join(exe), b"exe").fixture("write the game");
            let package = root.join("proxy.zip");
            write_zip_package(&package, &[(proxy, "proxy"), ("readme.txt", "notes")]);

            let report = analyze_package(&package, &root).fixture("analyze");
            let options = crate::prelude::CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = crate::prelude::build_install_plan(&report, &options);
            let operation = plan
                .operations
                .iter()
                .find(|operation| operation.source_root.eq_ignore_ascii_case(proxy))
                .fixture("the proxy has an install operation");
            assert_eq!(operation.target_kind, crate::prelude::TargetKind::Bootstrap, "{proxy}");
            remove_directory_if_exists(&root).fixture("remove fixture");
        }
    }


    /// Cases for `xlive_and_dxgi_proxies_are_bootstrap_steps`, declared apart from the logic that reads them.
    fn xlive_and_dxgi_proxies_are_bootstrap_steps_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("GTAIV.exe", "xlive.dll"), ("GTA5.exe", "dxgi.dll")];
    }
    #[test]
    fn folders_shipping_the_same_file_names_are_alternatives()
    {
        let roots = BTreeMap::from([
            (
                "a".to_string(),
                shared_candidate("Main Files/common", &["handling.cfg"]),
            ),
            (
                "b".to_string(),
                shared_candidate("Minimal Edition/common", &["handling.cfg"]),
            ),
            (
                "c".to_string(),
                shared_candidate("IV/common", &["handling.cfg"]),
            ),
        ]);

        let mut state = EntryClassificationState::default();
        super::mark_shared_payload_options(&roots, &["iv"], &mut state);

        assert!(state.option_roots.contains("Main Files/common"));
        // A candidate inside a marked family folder is represented by the
        // family folder itself, so one include covers its whole tree.
        assert!(state.option_roots.contains("Minimal Edition"));
        assert!(
            !state.option_roots.contains("IV/common"),
            "adapter variant folders are cumulative, not alternatives"
        );
        assert!(
            state
                .context_hints
                .iter()
                .any(|hint| hint.contains("alternatives"))
        );
    }

    #[test]
    fn a_file_name_subset_is_an_overlay_unless_it_names_an_edition()
    {
        let overlay = BTreeMap::from([
            (
                "main".to_string(),
                shared_candidate("Storyline Improvement", &["a.txd", "b.txd", "c.txd"]),
            ),
            (
                "bonus".to_string(),
                shared_candidate(".Bonus/Upscaled", &["a.txd", "b.txd"]),
            ),
        ]);
        let mut state = EntryClassificationState::default();
        super::mark_shared_payload_options(&overlay, &[], &mut state);
        assert!(!state.option_roots.contains(".Bonus"));
        let editions = BTreeMap::from([
            (
                "main".to_string(),
                shared_candidate("Main Files/common", &["a.txd", "b.txd", "c.txd"]),
            ),
            (
                "edition".to_string(),
                shared_candidate("Minimal Edition/common", &["a.txd"]),
            ),
        ]);
        let mut edition = EntryClassificationState::default();
        super::mark_shared_payload_options(&editions, &[], &mut edition);
        assert!(
            edition.option_roots.contains("Minimal Edition"),
            "a reduced edition is an alternative, not an overlay"
        );
    }

    #[test]
    fn sibling_resolution_folders_are_mutually_exclusive_options()
    {
        let root = test_root("variant_resolution_folders");
        let package = root.join("variants.zip");
        write_zip_package(
            &package,
            &[
                ("720p/My Mod/data/fonts.dat", "small"),
                ("1080p/My Mod/data/fonts.dat", "large"),
            ],
        );

        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert!(report.option_groups.contains(&"720p".to_string()));
        assert!(report.option_groups.contains(&"1080p".to_string()));
        assert!(
            report
                .context_hints
                .iter()
                .any(|hint| hint.contains("mutually exclusive variant folders"))
        );

        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations.is_empty(),
            "a choice between variants must not install every variant"
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn sibling_runtime_versions_are_one_family_but_unrelated_folders_are_not()
    {
        assert_eq!(
            variant_family_key("AsiVersion"),
            variant_family_key("WrapperVersion")
        );
        assert_eq!(
            variant_family_key("Loadscreens 2K Definitive"),
            variant_family_key("Loadscreens 4K Definitive")
        );
        assert!(variant_family_key("models").is_none());
        assert!(variant_family_key("Proper Fixes").is_none());
    }

    #[test]
    fn goal_and_quantity_tiers_are_one_family()
    {
        let less = variant_family_key("For Less Mods");
        let more = variant_family_key("For More Mods");
        assert_eq!(less, more);
        let low_quantity = variant_family_key("0,1x traffic");
        let high_quantity = variant_family_key("5x traffic 5x peds");
        assert_eq!(low_quantity, high_quantity);
        assert_eq!(low_quantity, variant_family_key("Stock Traffic (Means Gta base)"));
        let default_density = variant_family_key("Default Trash Density");
        assert_eq!(default_density, variant_family_key("More Trash Density"));
        assert_eq!(default_density, variant_family_key("Remove All Trash"));
    }

    #[test]
    fn manual_install_and_tool_installer_are_one_delivery_choice()
    {
        let manual = variant_family_key("Manual install");
        assert_eq!(manual, variant_family_key("OIV installer"));
        assert_eq!(manual, Some("kind:install-mode".to_string()));
        assert!(variant_family_key("Screenshots").is_none());
    }

    #[test]
    fn readme_prose_install_options_become_option_folders()
    {
        let root = test_root("readme_install_options");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("lights.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "File contains two main different install options, HPS (4139 lights) and LED (4421 lights).\n",
                ),
                ("Set/HPS Lights/a.dat", "hps"),
                ("Set/LED Lights/b.dat", "led"),
                ("Other/Alpha/x.dat", "alpha"),
                ("Other/Beta/y.dat", "beta"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert!(report.option_groups.iter().any(|option| option == "Set/HPS Lights"));
        assert!(report.option_groups.iter().any(|option| option == "Set/LED Lights"));
        assert!(!report.option_groups.iter().any(|option| option == "Other/Alpha"));
        assert!(!report.option_groups.iter().any(|option| option == "Other/Beta"));
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }
