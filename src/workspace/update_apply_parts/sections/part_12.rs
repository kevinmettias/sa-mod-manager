
    #[test]
    fn rollback_restores_version_write_failures_and_retries_failed_items()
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
        let batch = UpdateBatch {
            version: 1,
            batch_id: "batch-rollback-statuses".to_string(),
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
                    status: "applied-version-write-failed".to_string(),
                    error: None,
                    reached_import: None,
                },
                UpdateBatchItem {
                    mod_id: "m".to_string(),
                    from_version: Some("1.0".to_string()),
                    to_version: "2.0".to_string(),
                    captured_key: Some(captured_key),
                    archive_sha256: None,
                    status: "rollback-failed".to_string(),
                    error: Some("previous failure".to_string()),
                    reached_import: None,
                },
            ],
            status: "partially-applied".to_string(),
            snapshot: None,
            environment_root: None,
            notes: Vec::new(),
        };
        write_batch(&game, &batch).fixture("write batch");
        let rolled =
            rollback_update_batch(&game, "batch-rollback-statuses", Redeployment::Skip).fixture("rollback");
        assert_eq!(rolled.batch.status, "rolled-back");
        assert!(rolled
            .batch
            .items
            .iter()
            .all(|item| item.status == "rolled-back"));
        assert_eq!(
            fs::read_to_string(
                game.join(".sa-mod-manager")
                    .join("library")
                    .join("m")
                    .join("source")
                    .join("Mod.asi")
            )
            .fixture("read source"),
            "one",
            "the pre-import version is restored"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
