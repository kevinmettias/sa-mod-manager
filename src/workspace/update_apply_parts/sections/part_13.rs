
    #[test]
    fn rollback_without_a_recorded_identity_is_incomplete()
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
        let batch = UpdateBatch {
            version: 1,
            batch_id: "batch-no-key".to_string(),
            plan_id: "plan".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            profile_revision: None,
            items: vec![UpdateBatchItem {
                mod_id: "m".to_string(),
                from_version: Some("1.0".to_string()),
                to_version: "2.0".to_string(),
                captured_key: None,
                archive_sha256: None,
                status: "applied".to_string(),
                error: None,
                reached_import: None,
            }],
            status: "applied".to_string(),
            snapshot: None,
            environment_root: None,
            notes: Vec::new(),
        };
        write_batch(&game, &batch).fixture("write batch");
        let rolled = rollback_update_batch(&game, "batch-no-key", Redeployment::Skip).fixture("rollback");
        assert_eq!(rolled.batch.status, "rollback-incomplete");
        assert_eq!(rolled.batch.items[0].status, "rollback-unavailable");
        assert!(
            rolled.batch.items[0]
                .error
                .as_deref()
                .unwrap_or_default()
                .contains("cannot be restored"),
            "{:?}",
            rolled.batch.items[0].error
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
