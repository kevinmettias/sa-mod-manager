
    #[test]
    fn doctor_reports_missing_linked_artifacts()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-artifacts-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let set = super::super::save_sets::save_sets_root(&root).join("main");
        fs::create_dir_all(&set).fixture("set dir");
        let missing = root.join("input-recording.json");
        fs::write(
            set.join("index.json"),
            serde_json::json!({
                "version": 1,
                "name": "main",
                "active": "rev1",
                "revisions": [{
                    "id": "rev1",
                    "captured_unix": 1,
                    "reason": "test",
                    "source": "live",
                    "roots": [],
                    "file_count": 0,
                    "total_bytes": 0,
                    "linked_artifacts": [{
                        "provider": "input-lab",
                        "format": "events",
                        "path": missing.display().to_string(),
                        "sha256": "sha256:test"
                    }]
                }]
            })
            .to_string(),
        )
        .fixture("index");
        let mut findings = Vec::new();
        collect_save_set_findings(&root, &mut findings);
        let artifact = findings
            .iter()
            .find(|finding| finding.id == "saves.linked-artifact-missing")
            .fixture("artifact finding");
        assert!(artifact.evidence[0].contains("input-recording.json"));
        remove_fixture(&root);
    }
