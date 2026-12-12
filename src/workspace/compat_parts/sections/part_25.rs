
    #[test]
    fn a_rule_is_about_distinct_mods_and_unless_means_another_mod()
    {
        // `when: [A, B]` was satisfied by one mod matching both tokens, and
        // the mods a rule is about counted toward its `unless`. The bundled
        // `proper-fixes-rosa-without-rosa` (unless `rosa_evolved`) could then
        // never fire, since the Proper Fixes variant's own id contains it, and
        // `priority-proper-fixes-above-rosa` matched Proper Fixes alone.
        let rule = |when: &[&str], unless: &[&str]| -> super::super::rules::CompatRule {
            return serde_json::from_value(serde_json::json!({
                "id": "t", "kind": "warning", "when": when, "unless": unless,
                "severity": "warning", "message": "m"
            }))
            .fixture("rule");
        };
        let ids = |values: &[&str]| -> BTreeSet<String> {
            return values.iter().map(|value| value.to_string()).collect();
        };
        let without_rosa = rule(&["proper_fixes_for_rosa_evolved"], &["rosa_evolved"]);
        assert!(
            is_rule_match(&without_rosa, &ids(&["proper_fixes_for_rosa_evolved"])),
            "the variant alone fires: its own id does not count as RoSA"
        );
        assert!(
            !is_rule_match(
                &without_rosa,
                &ids(&["proper_fixes_for_rosa_evolved", "rosa_evolved_june"])
            ),
            "another mod matching `unless` suppresses it"
        );
        let pair = rule(&["proper_fixes_for_rosa_evolved", "rosa_evolved"], &[]);
        assert!(
            !is_rule_match(&pair, &ids(&["proper_fixes_for_rosa_evolved"])),
            "one mod is not the pair the rule is about"
        );
        assert!(is_rule_match(
            &pair,
            &ids(&["proper_fixes_for_rosa_evolved", "rosa_evolved_june"])
        ));
    }
