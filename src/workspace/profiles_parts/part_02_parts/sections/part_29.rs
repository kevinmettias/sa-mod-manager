    #[test]
    fn a_priority_pin_must_name_a_folder_of_the_profiles_mods()
    {
        // A run applies a ModLoader priority pin only to a folder one of the
        // profile's mods provides. `profile-priority p 100_modhh 90` (a typo)
        // was stored without a word and never applied, so the order the user
        // asked for silently did not happen. It is still kept (a mod providing
        // it may come later), but the caller now learns it reaches nothing.
        const PINNED: i32 = 90;
        let game_root = test_root("profile_priority_folder");
        let config = game_root.join("mods").join("pack").join("mod.json");
        fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1, "id": "pack", "package": "x", "enabled": true,
                "install_roots": [{"source": ".", "target": "modloader/Pack", "kind": "modloader", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write mod.json");
        let entry = ProfileModEntry {
            id: "pack".to_string(),
            enabled: true,
            load_order: 0,
            config: config.clone(),
            root_overrides: BTreeMap::new(),
        };
        write_profile_json(&game_root, &ProfileJson { name: "p".to_string(), mods: vec![entry], ..Default::default() })
            .fixture("write profile");

        let typo = set_profile_folder_priority(&game_root, "p", "Pakc", Some(PINNED)).fixture("pin a typo");
        assert_eq!(typo, PinReach::NoFolder(vec!["Pack".to_string()]), "the typo reaches no folder");
        let pinned = set_profile_folder_priority(&game_root, "p", "pack", Some(PINNED)).fixture("pin the folder");
        assert_eq!(pinned, PinReach::Applies, "a folder of the profile's mod");
        set_profile_folder_priority(&game_root, "p", "Pakc", None).fixture("clear the typo");
        let overrides = read_modloader_overrides(&state_directory(&game_root), "p");
        assert_eq!(overrides.values().copied().collect::<Vec<_>>(), vec![PINNED], "{overrides:?}");
        remove_test_profile(&game_root);
    }
