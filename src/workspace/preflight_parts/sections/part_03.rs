
    #[test]
    fn readme_conflict_names_match_whole_distinctive_tokens()
    {
        let owner = EnabledModFacts {
            id: "some_owner".to_string(),
            name: None,
            conflicts: Vec::new(),
        };
        let enb = EnabledModFacts {
            id: "1464389030_simple_enb1.2by_danvsw".to_string(),
            name: Some("Simple ENB".to_string()),
            conflicts: Vec::new(),
        };
        // "ENB" alone is generic vocabulary; it must not accuse every ENB mod.
        assert!(!mod_named_in_readme_conflict("any other enb preset", &enb, &owner));

        let fusion = EnabledModFacts {
            id: "gtaiv.eflc.fusionfix-v5.1.2".to_string(),
            name: Some("FusionFix".to_string()),
            conflicts: Vec::new(),
        };
        assert!(mod_named_in_readme_conflict(
            "-latest fusionfix version with color filters and new graphic settings",
            &fusion,
            &owner
        ));
        assert!(!mod_named_in_readme_conflict("-dxvk, dxwrapper, wined3d", &fusion, &owner));

        let dxvk = EnabledModFacts {
            id: "stutter_and_low_fps_fix_dxvk_2.3_stable".to_string(),
            name: None,
            conflicts: Vec::new(),
        };
        assert!(mod_named_in_readme_conflict("-dxvk, dxwrapper", &dxvk, &owner));
    }
