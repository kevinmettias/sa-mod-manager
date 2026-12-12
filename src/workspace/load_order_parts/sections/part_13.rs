
    #[test]
    fn loot_rules_become_ordering_edges()
    {
        let rules = LootRules {
            plugins: vec![
                loot_rule("skyui.esp", LootLinks { after: &["skyrim.esm"], before: &["hudmod.esp"], required: &["dawnguard.esm"] }, Some("ui")),
                loot_rule("base.esp", LootLinks { after: &[], before: &[], required: &[] }, Some("base")),
            ],
            groups: vec![LootGroupRule {
                name: "ui".to_string(),
                after: vec!["base".to_string()],
            }],
        };
        let mods = matchable_mod(&[
            "skyrim.esm",
            "dawnguard.esm",
            "hudmod.esp",
            "skyui.esp",
            "base.esp",
        ]);
        let batch = build_loot_constraints(&rules, &mods, "userlist.yaml");
        let edges: BTreeSet<(String, String)> = edge_set(&batch).into_iter().collect();
        let expect = [
            ("skyrim.esm", "skyui.esp"),
            ("dawnguard.esm", "skyui.esp"),
            ("skyui.esp", "hudmod.esp"),
            ("base.esp", "skyui.esp"),
        ];
        assert_eq!(
            edges,
            expect
                .iter()
                .map(|(before, after)| (before.to_string(), after.to_string()))
                .collect()
        );
        assert!(batch.reports.iter().all(|report| report.status.is_empty()));
        assert!(batch.unmatched.is_empty());
    }
