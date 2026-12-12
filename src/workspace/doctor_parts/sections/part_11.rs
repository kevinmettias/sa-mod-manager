
    #[test]
    fn doctor_reports_save_files_missing_from_storage()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-save-objects-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let sets = super::super::save_sets::save_sets_root(&root);
        let set = sets.join("main");
        fs::create_dir_all(set.join("revisions").join("rev1").join("roots").join("0"))
            .fixture("revision dir");
        fs::write(
            set.join("revisions")
                .join("rev1")
                .join("roots")
                .join("0")
                .join("GTASAsf2.b"),
            b"legacy",
        )
        .fixture("legacy copy");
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
                    "roots": [{
                        "label": "saves",
                        "total_bytes": SAMPLE_BYTES,
                        "files": [
                            {"path": "GTASAsf1.b", "sha256": "sha256:missing", "bytes": 1},
                            {"path": "GTASAsf2.b", "sha256": "sha256:legacy", "bytes": 1}
                        ]
                    }],
                    "file_count": SAMPLE_FILE_COUNT,
                    "total_bytes": SAMPLE_BYTES
                }]
            })
            .to_string(),
        )
        .fixture("index");
        let mut findings = Vec::new();
        collect_save_set_findings(&root, &mut findings);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].id, "saves.objects-missing");
        assert_eq!(findings[0].evidence.len(), 1, "legacy copies are not damage");
        assert!(findings[0].evidence[0].contains("GTASAsf1.b"));
        remove_fixture(&root);
    }
