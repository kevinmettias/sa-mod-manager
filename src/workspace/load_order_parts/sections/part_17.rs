
    #[test]
    fn identical_loot_edges_are_recorded_once()
    {
        let rules = LootRules {
            plugins: vec![
                loot_rule("later.esp", LootLinks { after: &["earlier.esp"], before: &[], required: &[] }, None),
                loot_rule("earlier.esp", LootLinks { after: &[], before: &["later.esp"], required: &[] }, None),
            ],
            groups: Vec::new(),
        };
        let mods = matchable_mod(&["later.esp", "earlier.esp"]);
        let batch = build_loot_constraints(&rules, &mods, "userlist.yaml");
        assert_eq!(batch.constraints.len(), 1);
        assert_eq!(batch.reports.len(), 1);
    }
