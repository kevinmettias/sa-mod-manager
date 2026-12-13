
    #[test]
    fn the_batch_outline_is_durable_before_mutation()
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
        let saw_pending = std::cell::RefCell::new(false);
        let callback = |_: UpdateApplyProgress| {
            if *saw_pending.borrow()
            {
                return;
            }
            let directory = state_directory(&game).join("update").join("batches");
            let Ok(entries) = fs::read_dir(directory) else {
                return;
            };
            for entry in entries.flatten()
            {
                let Ok(text) = fs::read_to_string(entry.path()) else {
                    continue;
                };
                let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                    continue;
                };
                let pending = value
                    .get("items")
                    .and_then(serde_json::Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .any(|item| item["status"] == "pending")
                    })
                    .unwrap_or(false);
                if pending
                {
                    *saw_pending.borrow_mut() = true;
                }
            }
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
        assert!(
            *saw_pending.borrow(),
            "the batch record must already name pending items before downloads/imports run"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
