
    #[test]
    fn apply_reports_progress_stages()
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
        // the callback runs on this thread inside the test body, and a runtime cell is the simplest way to collect from it
        let events = std::cell::RefCell::new(Vec::new());
        let callback = |progress: UpdateApplyProgress| {
            events.borrow_mut().push(progress);
        };
        let _ = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: Some(&callback),
    })
        .fixture("apply");
        let events = events.into_inner();
        assert!(events
            .iter()
            .any(|progress| progress.stage == "applying a"));
        assert!(events
            .iter()
            .any(|progress| progress.stage == "applying b"));
        assert_eq!(events.last().fixture("finished").stage, "finished");
        assert!(events.iter().all(|progress| progress.total_items == SAMPLE_ITEM_COUNT));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
