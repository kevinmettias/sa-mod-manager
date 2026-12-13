
    /// The mods the fixture writes: id, enabled flag and its `requires` JSON.
    const SAMPLE_REQUIREMENT_CASES: [(&str, bool, &str); 2] =
        [("a", true, r#"["b"]"#), ("b", false, "[]")];

    #[test]
    fn preflight_reasons_about_the_mods_the_run_actually_deploys()
    {
        // The run skips a mod whose own mod.json is disabled. Preflight and
        // the conflict index counted it anyway: it satisfied another mod's
        // `requires` (that mod then ran without its dependency) and was
        // reported as sharing a file it never copies.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-deployed-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let mut configs = Vec::new();
        for (id, enabled, requires) in SAMPLE_REQUIREMENT_CASES
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("files")).fixture("create fixture");
            fs::write(source.join("files").join("same.cs"), id.as_bytes()).fixture("write fixture");
            let config_path = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config_path.parent().fixture("parent")).fixture("create fixture");
            fs::write(
                &config_path,
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":{enabled},"requires":{requires},"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                    source.display().to_string().replace('\\', "\\\\")
                ),
            )
            .fixture("write fixture");
            configs.push(config_path);
        }
        fs::write(
            profiles.join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
                configs[0].display().to_string().replace('\\', "\\\\"),
                configs[1].display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight runs");
        assert!(
            outcome.blockers.iter().any(|line| line.contains("a requires `b`")),
            "b never deploys, so a's requirement is unmet: {:?}",
            outcome.blockers
        );
        assert!(
            !outcome.warnings.iter().any(|line| line.contains("shared by more than one mod")),
            "only a copies same.cs: {:?}",
            outcome.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
