
    #[test]
    fn mo2_disabled_entries_keep_their_positions_in_the_order()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-mo2-slots-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "slots".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0),
                export_entry("middle", ProfileModActivation::Enabled, 1),
                export_entry("high", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "+high\n-middle\n+low\n").fixture("write list");
        let imported = import_profile_order(
            &root,
            "slots",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Mo2,
                apply_activation: false,
                dry_run: false,
            },
        )
        .fixture("import list");
        assert_eq!(
            imported.matched,
            vec![
                "low".to_string(),
                "middle".to_string(),
                "high".to_string()
            ],
            "a disabled middle entry keeps its slot between low and high"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
