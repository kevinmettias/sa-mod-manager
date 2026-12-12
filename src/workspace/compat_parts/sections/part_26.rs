
    #[test]
    fn exact_rule_tokens_distinguish_a_mod_from_its_variant()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-exact-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        let write_profile = |ids: &[&str]| {
            let mods: Vec<serde_json::Value> = ids
                .iter()
                .map(|id| {
                    serde_json::json!({
                        "id": id,
                        "enabled": true,
                        "load_order": SAMPLE_LOAD_ORDER,
                        "config": format!("{id}/mod.json"),
                    })
                })
                .collect();
            let profile = serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": mods
            });
            fs::write(
                profiles.join("p.json"),
                serde_json::to_string(&profile).fixture("serialize"),
            )
            .fixture("write fixture");
        };
        let rule = |ids: &[&str]| -> bool {
            write_profile(ids);
            check_profile_compat(&root, "p")
                .fixture("check")
                .iter()
                .any(|finding| finding.rule == "proper-fixes-standard-and-rosa-variant")
        };

        assert!(
            rule(&["proper_fixes", "proper_fixes_for_rosa_evolved"]),
            "both variants are redundant"
        );
        assert!(!rule(&["proper_fixes"]), "the standard pack alone is fine");
        assert!(
            !rule(&["proper_fixes_for_rosa_evolved"]),
            "the RoSA variant alone must not satisfy the `=proper_fixes` token"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
