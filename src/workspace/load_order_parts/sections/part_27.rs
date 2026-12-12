
    #[test]
    fn profile_order_exports_as_mo2_and_plugin_lists()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-order-export-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&game_root).expect("create fixture state");
        let profile = ProfileJson {
            name: "export".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0), // literal: allow test fixture value is the specimen under judgment
                export_entry("off", ProfileModActivation::Disabled, 1), // literal: allow test fixture value is the specimen under judgment
                export_entry("high", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&game_root, &profile).expect("write fixture profile");

        let mo2_path = game_root.join("modlist.txt");
        let report = export_profile_order(
            &game_root,
            "export",
            &mo2_path,
            ExternalOrderFormat::Mo2,
        )
            .expect("export MO2 list");
        assert_eq!(report.format, "mo2");
        assert_eq!(report.enabled, SAMPLE_TWO as usize);
        assert_eq!(report.disabled, 1);
        assert_eq!(
            fs::read_to_string(&mo2_path).expect("read MO2 list"),
            "+high\r\n-off\r\n+low"
        );

        let plugins_path = game_root.join("plugins.txt");
        export_profile_order(
            &game_root,
            "export",
            &plugins_path,
            ExternalOrderFormat::Plain,
        )
            .expect("export plugin list");
        assert_eq!(
            fs::read_to_string(&plugins_path).expect("read plugin list"),
            "*low\r\noff\r\n*high",
            "a disabled plugin is exported unprefixed so the activation survives the round trip"
        );
        fs::remove_dir_all(&game_root).expect("remove fixture");
    }

    #[test]
    fn an_exported_order_breaks_ties_the_way_a_run_does()
    {
        // Two mods at the same load_order (a missing load_order reads as 100,
        // as the first mod added is) deploy by id, so the later id wins. The
        // export broke the tie the other way, so MO2 gave the other mod the
        // priority and the order did not come back unchanged.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-order-export-tie-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&game_root).expect("create fixture state");
        let tied = SAMPLE_TWO;
        let profile = ProfileJson {
            name: "tie".to_string(),
            mods: vec![
                export_entry("a", ProfileModActivation::Enabled, tied),
                export_entry("b", ProfileModActivation::Enabled, tied),
            ],
            ..Default::default()
        };
        write_profile_json(&game_root, &profile).expect("write fixture profile");

        let mo2_path = game_root.join("modlist.txt");
        export_profile_order(&game_root, "tie", &mo2_path, ExternalOrderFormat::Mo2).expect("export MO2 list");
        assert_eq!(
            fs::read_to_string(&mo2_path).expect("read MO2 list"),
            "+b\r\n+a",
            "the mod a run lets win is MO2's top priority"
        );
        let plugins_path = game_root.join("plugins.txt");
        export_profile_order(&game_root, "tie", &plugins_path, ExternalOrderFormat::Plain)
            .expect("export plugin list");
        assert_eq!(fs::read_to_string(&plugins_path).expect("read plugin list"), "*a\r\n*b");
        fs::remove_dir_all(&game_root).expect("remove fixture");
    }
