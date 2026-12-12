
    #[test]
    fn stop_on_error_skips_the_remaining_updates()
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
        assert_eq!(plan.items.len(), SAMPLE_ITEM_COUNT);
        let mut archives = BTreeMap::new();
        archives.insert("a".to_string(), root.join("missing-a.zip"));
        archives.insert("b".to_string(), root.join("missing-b.zip"));
        let applied = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: true,
        progress: None,
    })
            .fixture("apply");
        let failed = applied
            .batch
            .items
            .iter()
            .filter(|item| item.status == "failed")
            .count();
        let skipped = applied
            .batch
            .items
            .iter()
            .filter(|item| item.status == "skipped-after-error")
            .count();
        assert_eq!(failed, 1);
        assert_eq!(skipped, 1);
        assert!(applied
            .batch
            .notes
            .iter()
            .any(|note| note.contains("stopped after the first failure")));
        assert_eq!(applied.batch.status, "failed");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
