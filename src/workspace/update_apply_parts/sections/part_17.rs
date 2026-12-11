
    #[test]
    fn applying_updates_is_refused_while_another_run_holds_the_lock()
    {
        let UpdateFixture { root, v1: _v1, v2: _v2 } = fixture();
        let game = root.join("game");
        let held = acquire_run_lock(&game).expect("first run lock");
        let error = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: "unused",
        archives: &BTreeMap::new(),
        redeploy: false,
        stop_on_error: false,
        progress: None,
    })
            .expect_err("a second writer must be refused");
        assert!(
            format!("{error}").contains("another run is already in progress"),
            "{error}"
        );
        let error = rollback_update_batch(&game, "unused", Redeployment::Skip)
            .expect_err("rollback is a writer too");
        assert!(
            format!("{error}").contains("another run is already in progress"),
            "{error}"
        );
        drop(held);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
