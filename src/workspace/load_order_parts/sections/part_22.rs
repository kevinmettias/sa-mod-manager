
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

    #[test]
    fn an_entry_that_names_a_mod_exactly_keeps_it_from_a_looser_name()
    {
        // `SkyGfx` exists only in MO2 but its name is contained in the
        // profile's `skygfx_hd`, which the list also names exactly further
        // down. The loose match took the mod's slot first, so skygfx_hd moved
        // to the top and beat a mod MO2 ranks above it.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-mo2-exact-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "exact".to_string(),
            mods: vec![
                export_entry("a", ProfileModActivation::Enabled, 0),
                export_entry("skygfx_hd", ProfileModActivation::Enabled, 1),
                export_entry("b", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "-SkyGfx\n+b\n+skygfx_hd\n+a\n").fixture("write list");

        let imported = import_profile_order(
            &root,
            "exact",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Mo2,
                apply_activation: false,
                dry_run: true,
            },
        )
        .fixture("import list");

        assert_eq!(
            imported.matched,
            vec!["a".to_string(), "skygfx_hd".to_string(), "b".to_string()],
            "skygfx_hd keeps the slot its own entry gives it"
        );
        assert!(imported.unmatched.iter().any(|name| name.starts_with("SkyGfx")), "{:?}", imported.unmatched);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
