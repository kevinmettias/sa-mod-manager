
    /// The mods the fixture writes: id, requires JSON and conflicts JSON.
    const SAMPLE_CONFLICT_CASES: [(&str, &str, &str); 3] = [
        ("proper_fixes_for_rosa_evolved", r#"["rosa_evolved"]"#, r#"["proper_fixes"]"#),
        ("a", r#"["=b"]"#, "[]"),
        ("b", "[]", "[]"),
    ];

    #[test]
    fn a_mods_requires_and_conflicts_never_match_the_mod_itself()
    {
        // `requires`/`conflicts` tokens matched every enabled id by substring,
        // the mod's own included, and had no `=exact` form: a mod requiring
        // `rosa_evolved` satisfied itself (its real dependency went unchecked)
        // and one declaring `conflicts: ["proper_fixes"]` blocked against
        // itself, while `=b` (the documented exact form) never matched `b`.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-self-match-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let mut mods = Vec::new();
        for (id, requires, conflicts) in SAMPLE_CONFLICT_CASES
        {
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
            fs::write(
                &config,
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","install_roots":[],"requires":{requires},"conflicts":{conflicts}}}"#
                ),
            )
            .fixture("write fixture");
            mods.push(format!(
                r#"{{"id":"{id}","enabled":true,"load_order":100,"config":"{}"}}"#,
                config.display().to_string().replace('\\', "\\\\")
            ));
        }
        fs::write(
            state.join("profiles").join("s.json"),
            format!(r#"{{"version":1,"name":"s","mods":[{}]}}"#, mods.join(",")),
        )
        .fixture("write profile");

        let report = preflight_profile(&root, "s", ForceMode::Unforced).fixture("preflight runs");
        assert!(
            report
                .blockers
                .iter()
                .any(|line| line.contains("requires `rosa_evolved`")),
            "the real dependency is checked: {:?}",
            report.blockers
        );
        assert!(
            !report.blockers.iter().any(|line| line.contains("conflicts with")),
            "a mod does not conflict with itself: {:?}",
            report.blockers
        );
        assert!(
            !report.blockers.iter().any(|line| line.starts_with("a requires")),
            "`=b` is satisfied by the enabled mod b: {:?}",
            report.blockers
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
