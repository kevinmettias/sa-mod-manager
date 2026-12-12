
    #[test]
    fn a_file_the_profile_skips_is_no_conflict()
    {
        // The run never copies a `skip_files` match, but the content index
        // listed it for every mod shipping it: a conflict, and a winner, for
        // a file no run writes.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-skip-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mut entries = Vec::new();
        for (index, id) in ["early", "late"].into_iter().enumerate()
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("payload")).fixture("create fixture");
            fs::write(source.join("payload").join("handling.cfg"), id).fixture("write fixture");
            fs::write(source.join("payload").join("readme.txt"), id).fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("config folder")).fixture("create fixture");
            fs::write(
                &config,
                serde_json::json!({
                    "version": 1,
                    "id": id,
                    "package": "x",
                    "source_root": source.display().to_string(),
                    "enabled": true,
                    "install_roots": [{"source": "payload", "target": "data", "kind": "direct", "enabled": true, "optional": false}]
                })
                .to_string(),
            )
            .fixture("write fixture");
            entries.push(serde_json::json!({
                "id": id,
                "enabled": true,
                "load_order": SAMPLE_LOAD_ORDER * (index as i32 + 1),
                "config": config.display().to_string()
            }));
        }
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({"version": 1, "name": "p", "mods": entries, "skip_files": ["readme.txt"]})
                .to_string(),
        )
        .fixture("write fixture");

        let conflicts = collect_profile_conflicts(&root, "p").fixture("conflicts");

        let targets: Vec<&str> = conflicts.iter().map(|conflict| conflict.target.as_str()).collect();
        assert_eq!(targets, vec!["data/handling.cfg"]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
