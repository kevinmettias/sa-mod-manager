    #[test]
    fn cleaning_up_a_run_again_leaves_a_later_run_alone()
    {
        // `cleanup-run` takes a journal path, and every prepare prints a new
        // one, so re-running an earlier cleanup (shell history) names a run
        // that is already rolled back. Its records still matched the files a
        // later run of the same mod deployed, so it rolled that run back and
        // restored its own stale originals over a file the game had updated
        // in between. A journal rolls back once.
        let game_root = test_root("run_cleanup_again");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("shared.txt"), b"modded").fixture("write fixture");
        fs::write(source.join("payload").join("added.txt"), b"added").fixture("write fixture");
        fs::write(game_root.join("shared.txt"), b"original").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: ".",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        let first = materialize_profile_for_run(&game_root, "default").fixture("first run");
        crate::planning::rollback_journal(&first, &game_root).fixture("clean up the first run");
        // A game update changes the original between the two runs.
        fs::write(game_root.join("shared.txt"), b"updated").fixture("update the original");
        let second = materialize_profile_for_run(&game_root, "default").fixture("second run");

        crate::planning::rollback_journal(&first, &game_root)
            .fixture("cleaning up a finished run again is not an error");

        assert_eq!(
            fs::read(game_root.join("shared.txt")).fixture("read shared"),
            b"modded",
            "the later run's file stays deployed"
        );
        assert!(game_root.join("added.txt").exists(), "and so does the file it added");
        crate::planning::rollback_journal(&second, &game_root).fixture("clean up the second run");
        assert_eq!(
            fs::read(game_root.join("shared.txt")).fixture("read shared"),
            b"updated",
            "the original the game updated comes back, not the older one"
        );
        assert!(!game_root.join("added.txt").exists());
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }
