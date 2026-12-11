
    #[test]
    fn recorded_choices_apply_to_copy_and_step_collisions()
    {
        let mut collisions = vec![CrossKindCollision {
            target: "pc/data/timecyclemodifiers2.dat".to_string(),
            copies: vec!["earlier".to_string()],
            steps: vec!["stepper".to_string()],
            chosen: None,
        }];
        assert_eq!(
            collisions[0].providers(),
            vec!["earlier".to_string(), "stepper".to_string()],
            "a choice may name either half"
        );
        let mut choices = BTreeMap::new();
        choices.insert(
            "PC/Data/TimecycleModifiers2.dat".to_ascii_lowercase(),
            "Stepper".to_string(),
        );
        apply_cross_kind_choices(&mut collisions, &choices);
        assert_eq!(
            collisions[0].chosen.as_deref(),
            Some("stepper"),
            "the stored decision uses the provider's canonical spelling"
        );
        choices.insert(
            "pc/data/timecyclemodifiers2.dat".to_string(),
            "gone".to_string(),
        );
        apply_cross_kind_choices(&mut collisions, &choices);
        assert_eq!(collisions[0].chosen, None, "a stale provider name is not applied");
    }
