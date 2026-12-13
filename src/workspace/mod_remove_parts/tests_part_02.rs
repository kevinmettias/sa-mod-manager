    #[test]
    fn a_removed_mods_rules_and_choices_do_not_pass_to_a_namesake()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-references-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("fix")).fixture("create fixture");
        let entry = |id: &str, load_order: i32| ProfileModEntry {
            id: id.to_string(),
            enabled: true,
            load_order,
            config: state.join("mods").join(id).join("mod.json"),
            ..Default::default()
        };
        let mut profile = ProfileJson {
            name: "refs".to_string(),
            mods: vec![entry("fix_hd", 0), entry("base", 1), entry("fix", LOAD_ORDER_STEP as i32)],
            load_order_rules: vec![ProfileOrderRule {
                before: "base".to_string(),
                after: "fix".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        profile.extra.insert("winners".to_string(), serde_json::json!({"x.dat": "fix"}));
        write_profile_json(&root, &profile).fixture("write fixture profile");
        remove_mod(&root, "fix", LibraryRetention::Discard).fixture("remove");
        let read = load_profile_for_edit(&root, "refs").fixture("read profile");
        assert!(read.load_order_rules.is_empty(), "{:?}", read.load_order_rules);
        assert!(!read.extra.contains_key("winners"), "{:?}", read.extra);
        let order = crate::workspace::plan_load_order(&root, "refs").fixture("plan order");
        let ids: Vec<&str> = order.order.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, vec!["fix_hd", "base"], "no rule names fix_hd");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_profile_removal_could_not_read_is_reported()
    {
        // A profile that does not parse was skipped without a word: once
        // repaired it still listed the removed mod, whose config was gone.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-unreadable-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
        fs::write(
            state.join("mods").join("probe").join("mod.json"),
            r#"{"version":1,"id":"probe","package":"x","install_roots":[]}"#,
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(state.join("profiles").join("broken.json"), r#"{"mods":[{"id":"probe""#).fixture("write fixture");

        let removal = plan_mod_removal(&root, "probe").fixture("plan removal");

        assert_eq!(removal.unreadable_profiles, vec!["broken".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
