
    #[test]
    fn an_imported_separator_counts_the_disabled_mods_the_profile_shows()
    {
        // A separator's position is a slot in the profile's whole list,
        // disabled mods included, but it was counted in the list of mods the
        // import reordered: a disabled mod above the anchor moved every
        // separator one row up, over the wrong mod.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-separator-slots-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "groups".to_string(),
            mods: vec![
                export_entry("off", ProfileModActivation::Disabled, 0),
                export_entry("low", ProfileModActivation::Enabled, 1),
                export_entry("high", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "+high\n+Graphics_separator\n+low\n").fixture("write list");

        import_profile_order(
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

        let mut shown = load_profile_for_edit(&root, "groups").fixture("read profile").mods;
        shown.sort_by(|left, right| {
            left.load_order
                .cmp(&right.load_order)
                .then_with(|| left.id.cmp(&right.id))
        });
        let separators = read_separators(&state_directory(&root), "groups");
        assert_eq!(separators.len(), 1);
        assert_eq!(
            shown[separators[0].position].id, "high",
            "the divider sits above high in the list the profile shows"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
