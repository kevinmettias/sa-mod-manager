

    #[test]
    fn a_root_override_typed_in_another_case_or_separator_still_applies()
    {
        // Roots are stored with forward slashes in their packaged case; the
        // run looks overrides up by that exact key. `cleo` or `Data\Maps`
        // typed on the command line must reach the root it names, and a
        // source no root has must be refused rather than reported as set.
        let root = test_root("profile_root_override_key");
        ensure_state(&root).fixture("create state");
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        let text = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": root.join("m.zip").display().to_string(),
            "enabled": true,
            "install_roots": [
                {"source": "CLEO", "target": "cleo", "kind": "cleo", "enabled": true},
                {"source": "Data/Maps", "target": "data/maps", "kind": "game", "enabled": true}
            ]
        });
        fs::write(&config, text.to_string()).fixture("write fixture");
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: vec![ProfileModEntry {
                id: "m".to_string(),
                enabled: true,
                load_order: SAMPLE_LOAD_ORDER,
                config: config.clone(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write profile");

        for source in a_root_override_typed_in_another_case_or_separator_still_applies_cases()
        {
            let selector = ProfileRootSelector {
                profile_name: "default",
                mod_id: "m",
                source,
            };
            set_profile_root_override(&root, selector, ProfileRootEnabledState::from_bool(false))
                .fixture("disable the root");
        }
        let entry = load_profile_for_edit(&root, "default").fixture("read profile").mods[0].clone();
        let roots = crate::planning::effective_install_roots(
            &read_mod_config_json(&config).fixture("read config").install_roots,
            &entry.root_overrides,
        );
        assert!(roots.is_empty(), "both roots are disabled: {:?}", roots.iter().map(|root| &root.source).collect::<Vec<_>>());

        let selector = ProfileRootSelector {
            profile_name: "default",
            mod_id: "m",
            source: "Textures",
        };
        assert!(
            set_profile_root_override(&root, selector, ProfileRootEnabledState::from_bool(false)).is_err(),
            "a root the mod does not have is refused"
        );
        remove_test_profile(&root);
    }


    /// Cases for `a_root_override_typed_in_another_case_or_separator_still_applies`, declared apart from the logic that reads them.
    fn a_root_override_typed_in_another_case_or_separator_still_applies_cases() -> Vec<&'static str>
    {
        return vec!["cleo", r"Data\Maps"];
    }