
    #[test]
    fn loot_default_group_reaches_plugins_without_an_entry()
    {
        let rules = LootRules {
            plugins: vec![loot_rule("base.esp", LootLinks { after: &[], before: &[], required: &[] }, Some("base"))],
            groups: vec![LootGroupRule {
                name: "default".to_string(),
                after: vec!["base".to_string()],
            }],
        };
        let mods = matchable_mod(&["base.esp", "extra.esp"]);
        let batch = build_loot_constraints(&rules, &mods, "userlist.yaml");
        let edges = edge_set(&batch);
        assert!(
            edges.contains(&("base.esp".to_string(), "extra.esp".to_string())),
            "an unlisted plugin belongs to the default group: {edges:?}"
        );
    }
