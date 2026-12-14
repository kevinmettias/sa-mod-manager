    #[test]
    fn a_rule_that_closes_a_cycle_is_refused_and_not_stored()
    {
        // `--rule first second`, `--rule second third`, then `--rule third
        // first`: the last rule was stored before the solve refused it, so
        // every later `load-order` on the profile failed with an
        // unsatisfiable cycle until all of its rules were cleared.
        // `conflict-prefer` stored the same closing rule, after moving the order.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-rule-cycle-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "chain".to_string(),
            mods: vec![
                export_entry("first", ProfileModActivation::Enabled, 0),
                export_entry("second", ProfileModActivation::Enabled, 1),
                export_entry("third", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        for (before, after) in [("first", "second"), ("second", "third")]
        {
            crate::workspace::update_profile_order_rules(
                &root,
                "chain",
                crate::workspace::RuleClear::Keep,
                &[(before.to_string(), after.to_string())],
            )
            .fixture("store a rule");
        }

        let closing = crate::workspace::update_profile_order_rules(
            &root,
            "chain",
            crate::workspace::RuleClear::Keep,
            &[("third".to_string(), "first".to_string())],
        );
        let preferred = crate::workspace::prefer_conflict_copy(&root, "chain", "third", "first");

        assert!(closing.is_err(), "the closing rule is refused");
        assert!(preferred.is_err(), "the preference that closes it is refused");
        let stored = load_profile_for_edit(&root, "chain").fixture("read profile");
        assert_eq!(stored.load_order_rules.len(), SAMPLE_TWO as usize, "{:?}", stored.load_order_rules);
        let order: Vec<i32> = stored.mods.iter().map(|entry| entry.load_order).collect();
        assert_eq!(order, vec![0, 1, SAMPLE_TWO], "the refused preference moved nothing");
        let cycle = plan_load_order(&root, "chain").fixture("plan").cycle;
        assert!(cycle.is_empty(), "the stored rules still solve: {cycle:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
