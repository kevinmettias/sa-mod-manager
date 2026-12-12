
    #[test]
    fn a_plan_never_overwrites_another_process_plan_made_in_the_same_second()
    {
        // Plan ids were `update-<seconds>-<counter>`, and every process's
        // counter starts at zero: two `update plan` commands within a second
        // wrote the same file, so applying the first reviewed plan id
        // installed the second plan. The plan below would get exactly the id
        // another process's plan already has.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-plan-id-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(state_directory(&game).join("profiles")).fixture("create fixture");
        fs::write(game.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(
            state_directory(&game).join("profiles").join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .fixture("write profile");
        let taken = format!(
            "update-{}-{}",
            unix_now(),
            NEXT_PLAN.load(std::sync::atomic::Ordering::Relaxed)
        );
        fs::create_dir_all(plans_root(&game)).fixture("create plans");
        let plan_path_value = plan_path(&game, &taken);
        fs::write(plan_path_value, "another process's plan").fixture("write plan");

        let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: None,
        include_dependencies: false,
        profile_only: false,
    }).fixture("plan");

        assert_ne!(plan.plan_id, taken, "a fresh id is chosen");
        assert_eq!(
            fs::read_to_string(plan_path(&game, &taken)).fixture("read"),
            "another process's plan",
            "the other plan is untouched"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
