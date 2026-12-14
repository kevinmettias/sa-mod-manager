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
