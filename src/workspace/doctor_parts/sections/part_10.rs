
    #[test]
    fn doctor_reports_a_bound_machine_state_save_set()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-bound-set-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile
            .extra
            .insert("save_set".to_string(), serde_json::json!("main"));
        write_profile_json(&root, &profile).fixture("profile");
        let set = super::super::save_sets::save_sets_root(&root).join("main");
        fs::create_dir_all(&set).fixture("set dir");
        let index = |provider: &str| {
            serde_json::json!({
                "version": 1,
                "name": "main",
                "active": "rev1",
                "revisions": [{
                    "id": "rev1",
                    "captured_unix": 1,
                    "reason": "test",
                    "source": "import",
                    "capture_provider": provider,
                    "roots": [],
                    "file_count": 0,
                    "total_bytes": 0
                }]
            })
            .to_string()
        };
        fs::write(set.join("index.json"), index("emulator")).fixture("index");
        let mut findings = Vec::new();
        collect_bound_save_set_findings(&root, "p", &mut findings);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].id, "saves.bound-machine-state");
        assert!(findings[0].evidence.iter().any(|line| line == "main"));

        fs::write(set.join("index.json"), index("save-file")).fixture("index");
        let mut findings = Vec::new();
        collect_bound_save_set_findings(&root, "p", &mut findings);
        assert!(findings.is_empty(), "a file-state set is playable");
        remove_fixture(&root);
    }
