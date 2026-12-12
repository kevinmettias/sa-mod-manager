
    #[test]
    fn an_installed_dependency_satisfies_a_requires_rule_in_any_case()
    {
        // Rule tokens match mod ids without regard to case, but the installed
        // dependency's id was compared exactly: `requires: PedFuncs` reported
        // PedFuncs missing with PedFuncs.asi in the game folder.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-requires-case-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        fs::write(root.join("PedFuncs.asi"), b"asi").fixture("write fixture");
        fs::write(
            profiles.join("p.json"),
            r#"{"version":1,"name":"p","mods":[{"id":"alpha","enabled":true,"load_order":100,"config":"alpha/mod.json"}]}"#,
        )
        .fixture("write fixture");
        let rules: Vec<super::super::rules::CompatRule> = serde_json::from_value(serde_json::json!([
            {"id": "needs-pedfuncs", "kind": "requires", "when": ["alpha"], "requires": "PedFuncs", "severity": "warning", "message": "m"}
        ]))
        .fixture("rules");

        let findings = check_profile_compat_with(&root, "p", rules).fixture("check");

        assert!(findings.is_empty(), "{findings:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
