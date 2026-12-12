
    #[test]
    fn an_interrupted_batch_rolls_back_only_applied_items()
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
            batch_id: "batch-interrupted".to_string(),
            plan_id: "plan".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            profile_revision: None,
            items: vec![
                UpdateBatchItem {
                    mod_id: "m".to_string(),
                    from_version: Some("1.0".to_string()),
                    to_version: "2.0".to_string(),
                    captured_key: Some(captured_key),
                    archive_sha256: None,
                    status: "applied".to_string(),
                    error: None,
                    reached_import: None,
                },
                UpdateBatchItem {
                    mod_id: "n".to_string(),
                    from_version: Some("1.0".to_string()),
                    to_version: "2.0".to_string(),
                    captured_key: None,
                    archive_sha256: None,
                    status: "pending".to_string(),
                    error: None,
                    reached_import: None,
                },
            ],
            status: "running".to_string(),
            snapshot: None,
            environment_root: None,
            notes: Vec::new(),
        };
        write_batch(&game, &batch).fixture("write interrupted batch");
        let rolled =
            rollback_update_batch(&game, "batch-interrupted", Redeployment::Skip).fixture("rollback");
        assert_eq!(rolled.batch.status, "rolled-back");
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
            "the applied item is restored from its captured version"
        );
        let pending = rolled
            .batch
            .items
            .iter()
            .find(|item| item.mod_id == "n")
            .fixture("pending item");
        assert_eq!(
            pending.status, "pending",
            "an item that was never applied is left alone"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
