
    #[test]
    fn an_interrupted_rollback_resumes_from_its_durable_progress()
    {
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
            .fixture("import v1");
        import_package_with_options_as(ImportRequest {
            package: &v2,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
            .fixture("import v2");
        let captured_key = list_mod_versions(&game, "m")
            .fixture("versions")
            .into_iter()
            .find(|entry| entry.reason == "pre-import")
            .map(|entry| entry.key)
            .fixture("pre-import capture");
        // An earlier rollback restored this item, then was terminated before it
        // could finish the batch or write the terminal state.
        let batch = UpdateBatch {
            version: 1,
            batch_id: "batch-rollback-interrupted".to_string(),
            plan_id: "plan".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            profile_revision: None,
            items: vec![
                UpdateBatchItem {
                    mod_id: "m".to_string(),
                    from_version: Some("1.0".to_string()),
                    to_version: "2.0".to_string(),
                    captured_key: Some(captured_key.clone()),
                    archive_sha256: None,
                    status: "rolled-back".to_string(),
                    error: None,
                    reached_import: None,
                },
                UpdateBatchItem {
                    mod_id: "n".to_string(),
                    from_version: None,
                    to_version: "2.0".to_string(),
                    captured_key: None,
                    archive_sha256: None,
                    status: "pending".to_string(),
                    error: None,
                    reached_import: None,
                },
            ],
            status: "rollback-running".to_string(),
            snapshot: None,
            environment_root: None,
            notes: Vec::new(),
        };
        write_batch(&game, &batch).fixture("write interrupted rollback");
        let rolled = rollback_update_batch(&game, "batch-rollback-interrupted", Redeployment::Skip)
            .fixture("resume rollback");
        assert_eq!(rolled.batch.status, "rolled-back");
        let restored_item = rolled
            .batch
            .items
            .iter()
            .find(|item| item.mod_id == "m")
            .fixture("restored item");
        assert_eq!(
            restored_item.status, "rolled-back",
            "already-restored progress is kept, not repeated"
        );
        // Re-running a completed rollback is a no-op rather than rescanning.
        let again = rollback_update_batch(&game, "batch-rollback-interrupted", Redeployment::Skip)
            .fixture("second rollback");
        assert_eq!(again.batch.status, "rolled-back");
        assert!(again.environment_rebuilt.is_none());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
