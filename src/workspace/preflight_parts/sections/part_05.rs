
    #[test]
    fn an_incompatibility_line_does_not_accuse_by_ordinary_prose_or_subject()
    {
        let storyline = EnabledModFacts {
            id: "storyline_improvement-2952-v1-1766614258".to_string(),
            name: Some("Storyline Improvement".to_string()),
            conflicts: Vec::new(),
        };
        let first_person = EnabledModFacts {
            id: "first_person_mod_fixed".to_string(),
            name: Some("First Person Mod Fixed".to_string()),
            conflicts: Vec::new(),
        };
        let hd_cj = EnabledModFacts {
            id: "hd_carl_johnson_main_file-2483-latest-1584399292".to_string(),
            name: Some("HD Carl Johnson".to_string()),
            conflicts: Vec::new(),
        };
        // "for the first time" and "main.scm" are prose and payload vocabulary,
        // not names of the mods in the profile.
        let line = "of course it is not compatible with other mods that replace the main.scm and script.img files. always start a new game if you will use this mod for the first time.";
        assert!(!mod_named_in_readme_conflict(line, &first_person, &storyline));
        assert!(!mod_named_in_readme_conflict(line, &hd_cj, &storyline));

        // The author's own mod name is the sentence subject: "RoSA is not
        // compatible with servers ..." is not an accusation of the RoSA family.
        let rosa = EnabledModFacts {
            id: "rosa_evolved_june".to_string(),
            name: Some("RoSA Evolved".to_string()),
            conflicts: Vec::new(),
        };
        let local_rosa = EnabledModFacts {
            id: "local_rosa_project_evolved".to_string(),
            name: Some("RoSA Project Evolved".to_string()),
            conflicts: Vec::new(),
        };
        let proper_fixes = EnabledModFacts {
            id: "proper_fixes_for_rosa_evolved".to_string(),
            name: Some("Proper Fixes for RoSA Evolved".to_string()),
            conflicts: Vec::new(),
        };
        let server_line =
            "rosa is not compatible with servers that heavily modify the map, usually servers with custom launchers.";
        assert!(!mod_named_in_readme_conflict(server_line, &local_rosa, &rosa));
        assert!(!mod_named_in_readme_conflict(server_line, &proper_fixes, &rosa));
    }
