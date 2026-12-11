    #[test]
    fn save_history_marks_pruned_snapshots_unavailable()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-history-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let present = root.join("present-snapshot");
        fs::create_dir_all(&present).expect("create fixture");
        let missing = root.join("pruned-snapshot");
        let path = provenance_path(&root, "saves.jsonl");
        append_jsonl(
            &path,
            &serde_json::json!({
                "version": 1,
                "kind": "snapshot",
                "directory": present.display().to_string(),
            }),
        )
        .expect("append provenance");
        append_jsonl(
            &path,
            &serde_json::json!({
                "version": 1,
                "kind": "snapshot",
                "directory": missing.display().to_string(),
            }),
        )
        .expect("append provenance");
        append_jsonl(
            &path,
            &serde_json::json!({"version": 1, "kind": "observed", "save": "GTASAsf1.b"}),
        )
        .expect("append provenance");
        let history = crate::workspace::saves_reconstruction::save_history(&root);
        assert_eq!(history.len(), SAMPLE_THREE);
        assert_eq!(history[0]["available"], serde_json::Value::Bool(true));
        assert_eq!(history[1]["available"], serde_json::Value::Bool(false));
        assert!(
            history[SAMPLE_COUNT].get("available").is_none(),
            "an observed save is not a snapshot"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
