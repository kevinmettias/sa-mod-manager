
    #[test]
    fn loot_rules_report_missing_plugins_without_edges()
    {
        let rules = LootRules {
            plugins: vec![
                loot_rule("absent.esp", LootLinks { after: &["target.esp"], before: &[], required: &[] }, None),
                loot_rule("present.esp", LootLinks { after: &["missing.esp"], before: &[], required: &[] }, None),
            ],
            groups: Vec::new(),
        };
        let mods = matchable_mod(&["present.esp", "target.esp"]);
        let batch = build_loot_constraints(&rules, &mods, "masterlist.yaml");
        assert_eq!(batch.unmatched, vec!["absent.esp".to_string()]);
        assert!(batch.constraints.is_empty());
        assert_eq!(batch.reports.len(), 1);
        assert_eq!(batch.reports[0].status, LOAD_ORDER_STATUS_MISSING);
        assert_eq!(batch.reports[0].source, LOAD_ORDER_CONSTRAINT_LOOT);
    }
