
    #[test]
    fn a_warning_rule_names_its_object_not_the_bullet()
    {
        let warning_entry = "* Nude Mod — ## WARNING Incompatible with German version!";
        assert_eq!(
            conflict_match_text(warning_entry),
            "## WARNING Incompatible with German version!",
            "a warning rule describes the bullet, so only its object can name a mod"
        );
        let list_entry = "-DXVK — These mods are NOT compatible with this preset:";
        assert_eq!(
            conflict_match_text(list_entry),
            list_entry,
            "a list rule keeps the bullet as the named target"
        );
        let plain = "Incompatible with FusionFix";
        assert_eq!(conflict_match_text(plain), plain);

        let owner = EnabledModFacts {
            id: "gentlemen_of_the_row".to_string(),
            name: None,
            conflicts: Vec::new(),
        };
        let stand_alone = EnabledModFacts {
            id: "sr2_female_nude_standalone_1-1-1558318499".to_string(),
            name: None,
            conflicts: Vec::new(),
        };
        let german = EnabledModFacts {
            id: "german_version_patch".to_string(),
            name: None,
            conflicts: Vec::new(),
        };
        let line = conflict_match_text(warning_entry).to_ascii_lowercase();
        assert!(!mod_named_in_readme_conflict(&line, &stand_alone, &owner));
        assert!(mod_named_in_readme_conflict(&line, &german, &owner));
    }
