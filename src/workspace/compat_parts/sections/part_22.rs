
    #[test]
    fn a_catalog_rule_fires_only_for_the_game_it_is_scoped_to()
    {
        // A rule's `adapter` scoped it nowhere: on San Andreas every rule
        // fired, a GTA IV one included, and on any other game none did, so a
        // user catalog could not warn about GTA IV, V or Saints Row mods.
        let rules: Vec<super::super::rules::CompatRule> = serde_json::from_value(serde_json::json!([
            {"id": "any", "kind": "warning", "when": ["alpha"], "severity": "warning", "message": "m"},
            {"id": "iv", "kind": "warning", "adapter": "gta-iv", "when": ["alpha"], "severity": "warning", "message": "m"},
            {"id": "v", "kind": "warning", "adapter": "gta-v", "when": ["alpha"], "severity": "warning", "message": "m"}
        ]))
        .fixture("rules");
        let fired = |executable: Option<&str>| {
            let root = env::temp_dir().join(format!(
                "sa-mod-manager-compat-scope-{}-{}-{}",
                executable.unwrap_or("none"),
                std::process::id(),
                unix_now()
            ));
            let profiles = state_directory(&root).join("profiles");
            fs::create_dir_all(&profiles).fixture("create fixture");
            if let Some(executable) = executable
            {
                fs::write(root.join(executable), b"exe").fixture("write fixture");
            }
            fs::write(
                profiles.join("p.json"),
                r#"{"version":1,"name":"p","mods":[{"id":"alpha","enabled":true,"load_order":100,"config":"alpha/mod.json"}]}"#,
            )
            .fixture("write fixture");
            let mut ids: Vec<String> = check_profile_compat_with(&root, "p", rules.clone())
                .fixture("check")
                .into_iter()
                .map(|finding| finding.rule)
                .collect();
            ids.sort();
            fs::remove_dir_all(&root).fixture("remove fixture");
            return ids;
        };

        assert_eq!(fired(None), vec!["any"], "San Andreas runs its own catalog");
        assert_eq!(fired(Some("GTAIV.exe")), vec!["iv"]);
    }
