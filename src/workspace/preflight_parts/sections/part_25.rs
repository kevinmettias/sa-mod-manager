    /// Load orders for the two fixture mods: the first loads before the second.
    const EARLIER_LOAD_ORDER: i32 = 100;
    const LATER_LOAD_ORDER: i32 = 200;

    #[test]
    fn a_winner_rule_that_matches_no_file_is_named()
    {
        // `profile-winner p data/handling.cfg a` for two ModLoader mods was
        // accepted and decided nothing: their files land in
        // modloader/<folder>/data/handling.cfg, which the pattern does not
        // match. Preflight named only a rule whose mod lacked the files it
        // matched, never one that matched no file at all.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-idle-winner-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let mut mods = Vec::new();
        for (id, order) in [("a", EARLIER_LOAD_ORDER), ("b", LATER_LOAD_ORDER)]
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("data")).fixture("create fixture");
            fs::write(source.join("data").join("handling.cfg"), id).fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            let document = serde_json::json!({
                "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": ".", "target": format!("modloader/{id}"), "kind": "modloader", "enabled": true, "optional": false}]
            });
            fs::write(&config, document.to_string()).fixture("write fixture");
            mods.push(serde_json::json!({"id": id, "enabled": true, "load_order": order, "config": config.display().to_string()}));
        }
        let profile = serde_json::json!({
            "version": 1, "name": "p", "mods": mods,
            "winners": {"data/handling.cfg": "a"}
        });
        fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

        assert!(
            report.warnings.iter().any(|warning| warning.contains("matches no file") && warning.contains("modloader/a/data/handling.cfg")),
            "{:?}",
            report.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
