
    #[test]
    fn unknown_loot_groups_are_reported()
    {
        let rules = LootRules {
            plugins: vec![loot_rule("base.esp", LootLinks { after: &[], before: &[], required: &[] }, Some("base"))],
            groups: vec![LootGroupRule {
                name: "ui".to_string(),
                after: vec!["base".to_string()],
            }],
        };
        let mods = matchable_mod(&["base.esp"]);
        let batch = build_loot_constraints(&rules, &mods, "userlist.yaml");
        assert!(
            batch.unmatched_groups.contains(&"ui".to_string()),
            "a group defined only elsewhere is named: {:?}",
            batch.unmatched_groups
        );
    }
