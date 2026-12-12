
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

    #[test]
    fn a_rule_requiring_an_exact_dependency_id_finds_it_installed()
    {
        // `=` marks a required id as exact. Preflight strips it before
        // looking the id up in the dependency catalog; a compatibility rule
        // did not, so `requires: "=pedfuncs"` reported PedFuncs missing with
        // PedFuncs.asi installed.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-requires-exact-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("PedFuncs.asi"), b"asi").fixture("install PedFuncs");
        let rule: super::super::rules::CompatRule = serde_json::from_value(serde_json::json!({
            "id": "needs-pedfuncs",
            "kind": "requires",
            "requires": "=pedfuncs",
            "severity": "error",
            "message": "needs PedFuncs",
        }))
        .fixture("rule");

        let finding = requires_finding(&root, &rule, &BTreeSet::new());

        assert!(finding.is_none(), "PedFuncs is installed: {finding:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
