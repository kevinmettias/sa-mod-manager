
    #[test]
    fn an_imported_list_entry_matching_several_mods_is_reported_not_guessed()
    {
        // A list name with no exact id falls back to a substring match. When
        // that matches several mods, the importer silently took the first and
        // gave it the entry's position; it must report the ambiguity instead.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-ambiguous-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "amb".to_string(),
            mods: vec![
                export_entry("skygfx", ProfileModActivation::Enabled, 0),
                export_entry("skygfx_hd", ProfileModActivation::Enabled, 1),
                export_entry("other", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("order.txt");
        fs::write(&list, "sky\nother\n").fixture("write list");

        let imported = import_profile_order(
            &root,
            "amb",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Plain,
                apply_activation: false,
                dry_run: true,
            },
        )
        .fixture("import list");

        assert_eq!(imported.matched, vec!["other".to_string()], "no mod is guessed for `sky`");
        assert!(
            imported.unmatched.iter().any(|name| name.starts_with("sky") && name.contains("ambiguous")),
            "the ambiguous entry is reported: {:?}",
            imported.unmatched
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
