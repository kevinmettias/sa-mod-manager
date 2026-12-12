
    #[test]
    fn mo2_separators_become_profile_separators_above_their_anchor()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-separators-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "groups".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0),
                export_entry("high", ProfileModActivation::Enabled, 1),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "+high\n+Graphics_separator\n+low\n").fixture("write list");
        let imported = import_profile_order(
            &root,
            "groups",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Mo2,
                apply_activation: false,
                dry_run: false,
            },
        )
        .fixture("import list");
        assert!(imported.unmatched.is_empty(), "{:?}", imported.unmatched);
        let separators = read_separators(&state_directory(&root), "groups");
        assert_eq!(separators.len(), 1);
        assert_eq!(separators[0].name, "Graphics");
        assert_eq!(
            separators[0].position, 1,
            "the divider sits above high in the ascending list"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
