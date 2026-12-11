
    #[test]
    fn the_gate_independently_checks_corpus_completeness()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-corpus-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
        let source = root.join("sources").join("m");
        fs::create_dir_all(&source).expect("create source");
        fs::write(source.join("payload.txt"), b"hello").expect("write payload");
        let config_path = state_directory(&root)
            .join("mods")
            .join("m")
            .join("mod.json");
        fs::create_dir_all(config_path.parent().expect("config parent"))
            .expect("create mod dir");
        fs::write(
            &config_path,
            serde_json::json!({
                "version": 1,
                "id": "m",
                "package": source.display().to_string(),
                "enabled": true,
                "source_root": source.display().to_string(),
                "install_roots": [{
                    "source": ".",
                    "target": "data",
                    "kind": "direct",
                    "enabled": true,
                    "optional": false
                }]
            })
            .to_string(),
        )
        .expect("write config");
        let manifest = state_directory(&root)
            .join("library")
            .join("m")
            .join("import.json");
        fs::create_dir_all(manifest.parent().expect("manifest parent"))
            .expect("create library");
        fs::write(
            &manifest,
            r#"{"version":1,"id":"m","package":"x","file_count":1,"total_bytes":5}"#,
        )
        .expect("write manifest");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).expect("write profile");

        let report = collect_completion_gate(&root, "p").expect("gate");
        let corpus = report
            .items
            .iter()
            .find(|item| item.id == "corpus")
            .expect("corpus item");
        assert_eq!(corpus.status, GateStatus::Ok, "{}", corpus.detail);

        fs::write(source.join("payload.txt"), b"changed-and-longer").expect("change source");
        let report = collect_completion_gate(&root, "p").expect("gate");
        let corpus = report
            .items
            .iter()
            .find(|item| item.id == "corpus")
            .expect("corpus item");
        assert_eq!(corpus.status, GateStatus::Attention);
        assert!(
            corpus
                .evidence
                .iter()
                .any(|line| line.contains("drifted") || line.contains("bytes")),
            "{:?}",
            corpus.evidence
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
