
    #[test]
    fn doctor_reports_version_history_with_missing_snapshots()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-versions-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let versions = state_directory(&root)
            .join("library")
            .join("m")
            .join("versions");
        fs::create_dir_all(&versions).fixture("versions");
        fs::write(
            versions.join("index.json"),
            r#"{"version":1,"mod_id":"m","entries":[{"key":"gone","captured_unix":1,"reason":"pre-import","files":1,"bytes":1}]}"#,
        )
        .fixture("index");
        let mut findings = Vec::new();
        collect_version_history_findings(&root, &mut findings);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].id, "updates.version-history-damaged");
        assert!(
            findings[0]
                .evidence
                .iter()
                .any(|line| line == "m: gone"),
            "{:?}",
            findings[0].evidence
        );
        remove_fixture(&root);
    }
