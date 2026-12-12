
    #[test]
    fn a_batch_restores_its_snapshot_after_the_game_folder_moved()
    {
        // A batch records its pre-update profile snapshot by absolute path.
        // Once the game folder moved, that path named the old place, and the
        // rollback ended incomplete with the snapshot "missing" though it had
        // moved along with the batch.
        let UpdateFixture { root, v1, .. } = fixture();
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
        let snapshot = snapshots_root(&game).join("batch-moved.json");
        let export = crate::workspace::profile_bundle::export_profile_bundle(&game, "default", Some(&snapshot))
            .fixture("snapshot the profile");
        let batch = UpdateBatch {
            version: 1,
            batch_id: "batch-moved".to_string(),
            plan_id: "plan".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            profile_revision: None,
            items: Vec::new(),
            status: "applied".to_string(),
            snapshot: Some(export.path.clone()),
            environment_root: None,
            notes: Vec::new(),
        };
        write_batch(&game, &batch).fixture("write batch");
        let moved = root.join("moved");
        copy_tree_contents(&game, &moved).fixture("copy the game folder");
        fs::remove_dir_all(&game).fixture("remove the old game folder");

        let rolled = rollback_update_batch(&moved, "batch-moved", Redeployment::Skip).fixture("rollback");

        assert_eq!(rolled.batch.status, "rolled-back", "{:?}", rolled.batch.notes);
        assert!(!game.exists(), "nothing is written to the old place");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
