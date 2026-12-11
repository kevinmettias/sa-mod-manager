
    #[test]
    fn mo2_export_writes_separators_at_their_display_slots()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-sep-export-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).expect("create fixture state");
        let profile = ProfileJson {
            name: "export-sep".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0),
                export_entry("high", ProfileModActivation::Enabled, 1),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).expect("write fixture profile");
        write_separators(
            &state_directory(&root),
            "export-sep",
            &[Separator {
                id: "separator-graphics".to_string(),
                name: "Graphics".to_string(),
                position: 1,
            }],
        )
        .expect("write separators");
        let path = root.join("modlist.txt");
        export_profile_order(&root, "export-sep", &path, ExternalOrderFormat::Mo2).expect("export MO2 list");
        assert_eq!(
            fs::read_to_string(&path).expect("read list"),
            "+high\r\n+Graphics_separator\r\n+low"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
