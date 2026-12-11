
    #[test]
    fn bethesda_plugin_list_markers_carry_activation()
    {
        let entries = parse_import_entries(
            "# This file was automatically generated\n*Skyrim.esm\nUpdate.esm\nDisabled.esp\n",
            ExternalOrderFormat::Bethesda,
        );
        let marked: Vec<(&str, Option<bool>)> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.enabled))
            .collect();
        assert_eq!(
            marked,
            vec![
                ("Skyrim.esm", Some(true)),
                ("Update.esm", Some(false)),
                ("Disabled.esp", Some(false)),
            ],
            "an unprefixed plugins.txt line is installed but disabled"
        );
    }
