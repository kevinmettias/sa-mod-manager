
    /// The fixture's order: `early` loads before `late`.
    const EARLY_LOAD_ORDER: i32 = 100;
    const LATE_LOAD_ORDER: i32 = 200;

    #[test]
    fn an_order_rule_the_load_order_breaks_is_named()
    {
        // `load-order <profile> --rule late early` stored a rule that `late`
        // loads before `early`, and `load-order` showed it as applied, but
        // only `--apply` writes the order. Every run deployed the profile's
        // own order against the rule, and nothing before the run said so.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-order-rule-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let mut members = Vec::new();
        for (id, load_order) in [("early", EARLY_LOAD_ORDER), ("late", LATE_LOAD_ORDER)]
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("data")).fixture("create fixture");
            fs::write(source.join("data").join(format!("{id}.dat")), id).fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            let document = serde_json::json!({
                "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": "data", "target": "data", "kind": "direct", "enabled": true, "optional": false}]
            });
            fs::write(&config, document.to_string()).fixture("write fixture");
            members.push(serde_json::json!({"id": id, "enabled": true, "load_order": load_order, "config": config.display().to_string()}));
        }
        let rule = serde_json::json!({"before": "late", "after": "early"});
        let profile = serde_json::json!({"version": 1, "name": "p", "mods": members, "load_order_rules": [rule]});
        fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

        let named = report
            .warnings
            .iter()
            .any(|warning| warning.contains("`late`") && warning.contains("`early`") && warning.contains("--apply"));
        assert!(named, "{:?}", report.warnings);
        crate::workspace::apply_load_order(&root, "p").fixture("apply the order");
        let applied = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(!applied.warnings.iter().any(|warning| warning.contains("--apply")), "{:?}", applied.warnings);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
