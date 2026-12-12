
    #[test]
    fn doctor_reports_an_interrupted_trash_batch()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-trash-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let batch = crate::workspace::trash::trash_root(&root).join("interrupted");
        fs::create_dir_all(&batch).fixture("create fixture");
        let manifest = serde_json::json!({
            "version": 1,
            "created_unix": unix_now(),
            "in_progress": true,
            "entries": [{
                "original": root.join("victim.txt").display().to_string(),
                "trashed": "file/0-victim.txt",
                "kind": "file"
            }]
        });
        fs::write(
            batch.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).fixture("serialize"),
        )
        .fixture("write manifest");
        let mut findings = Vec::new();
        collect_trash_findings(&root, &mut findings);
        let finding = findings
            .iter()
            .find(|finding| finding.id == "trash-batch-incomplete")
            .fixture("interrupted trash batch is reported");
        assert!(
            finding
                .suggested_fix
                .as_deref()
                .is_some_and(|fix| fix.contains("trash restore interrupted")),
            "{finding:?}"
        );
        remove_fixture(&root);
    }
