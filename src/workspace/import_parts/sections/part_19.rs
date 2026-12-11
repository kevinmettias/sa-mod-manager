
    #[test]
    fn a_removed_stored_root_suggests_the_option_that_keeps_it()
    {
        let options = vec![
            "EN".to_string(),
            "EN/(settings)".to_string(),
            "PT".to_string(),
        ];
        let removed = vec![(
            "en/pedskills".to_string(),
            "modloader/pedskills".to_string(),
        )];
        assert_eq!(
            suggested_includes(&options, &removed),
            BTreeSet::from(["EN".to_string()]),
            "the shallow option is enough for a child root"
        );
        let deep = vec![(
            "en/(settings)/(hard, mod default)".to_string(),
            "x".to_string(),
        )];
        assert_eq!(
            suggested_includes(&options, &deep),
            BTreeSet::from(["EN/(settings)".to_string()]),
            "the deepest selecting option is the smallest selection"
        );
        let plan_change = vec![(
            ".".to_string(),
            "modloader/water fix".to_string(),
        )];
        assert!(
            suggested_includes(&options, &plan_change).is_empty(),
            "a root outside every option is a plan change, not a missing selection"
        );
    }
