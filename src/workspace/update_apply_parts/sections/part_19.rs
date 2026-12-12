
    #[test]
    fn continue_on_error_tries_the_remaining_updates()
    {
        let PendingUpdateCase { root, game } = two_mods_with_pending_updates();
        let plan =
            build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: None,
        include_dependencies: true,
        profile_only: false,
    }).fixture("plan");
        let mut archives = BTreeMap::new();
        archives.insert("a".to_string(), root.join("missing-a.zip"));
        archives.insert("b".to_string(), root.join("missing-b.zip"));
        let applied = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: None,
    })
            .fixture("apply");
        assert_eq!(applied.batch.items.len(), SAMPLE_ITEM_COUNT);
        assert!(applied
            .batch
            .items
            .iter()
            .all(|item| item.status == "failed"));
        assert!(applied
            .batch
            .notes
            .iter()
            .all(|note| !note.contains("stopped after the first failure")));
        assert!(
            applied
                .batch
                .notes
                .iter()
                .any(|note| note.contains("results:") && note.contains("2 failed")),
            "the batch distinguishes outcome kinds: {:?}",
            applied.batch.notes
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
