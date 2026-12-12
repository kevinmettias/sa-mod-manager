
    #[test]
    fn a_batch_whose_items_failed_before_importing_rolls_back_cleanly()
    {
        // Both archives were missing, so nothing was captured or imported.
        // The rollback still counted the `failed` items as changed and with
        // no captured version called them unrestorable: the batch could
        // never become `rolled-back`, on any re-run.
        let PendingUpdateCase { root, game } = two_mods_with_pending_updates();
        let plan = build_update_plan(UpdatePlanRequest {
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

        let rolled = rollback_update_batch(&game, &applied.batch.batch_id, Redeployment::Skip).fixture("rollback");

        assert_eq!(rolled.batch.status, "rolled-back", "{:?}", rolled.batch.items);
        assert!(
            rolled
                .batch
                .items
                .iter()
                .all(|item| item.status != "rollback-unavailable"),
            "{:?}",
            rolled.batch.items
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
