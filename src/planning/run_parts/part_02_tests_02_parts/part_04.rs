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

    #[test]
    fn a_skip_pattern_with_a_folder_holds_back_the_file_whatever_the_root()
    {
        // `profile-skip <profile> data/handling.cfg` was matched against the
        // file's path below its root's source. A root whose source is the
        // folder itself (here `payload` -> `data`) places the file as
        // `handling.cfg` below it, so the pattern never matched and the run
        // copied the file the user had asked it to hold back.
        let game_root = test_root("run_skip_folder_pattern");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("handling.cfg"), b"modded").fixture("write fixture");
        fs::write(source.join("payload").join("timecyc.dat"), b"modded").fixture("write fixture");
        fs::create_dir_all(game_root.join("data")).fixture("create fixture");
        fs::write(game_root.join("data").join("handling.cfg"), b"original").fixture("write fixture");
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
                target: "data",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        crate::workspace::set_profile_skip_file(
            &game_root,
            "default",
            "data/handling.cfg",
            ProfileModActivation::Enabled,
        )
        .fixture("skip the file");

        let journal = materialize_profile_for_run(&game_root, "default").fixture("run");

        assert_eq!(
            fs::read(game_root.join("data").join("handling.cfg")).fixture("read"),
            b"original",
            "the skipped file is not copied"
        );
        assert_eq!(
            fs::read(game_root.join("data").join("timecyc.dat")).fixture("read"),
            b"modded",
            "the rest of the root still is"
        );
        crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[cfg(windows)]
    #[test]
    fn a_launch_that_hands_the_game_off_is_cleaned_up_after_the_game()
    {
        // Steam and the Rockstar launcher restart a game started directly,
        // and a launcher starts the game and exits: the process a launch
        // started is not the game. The run was rolled back as soon as that
        // process exited, under the game still starting. Here `cmd /C start`
        // hands off to the game (a copy of ping that runs about three
        // seconds) and exits at once.
        let game_root = test_root("launch_handoff");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
        let system = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        fs::copy(Path::new(&system).join("System32").join("PING.EXE"), game_root.join("gta_sa.exe"))
            .fixture("the stand-in game");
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
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
        crate::workspace::set_profile_launch_executable(&game_root, "default", Some(shell))
            .fixture("set launcher");
        crate::workspace::set_profile_launch_args(
            &game_root,
            "default",
            vec![
                "/C".to_string(),
                "start".to_string(),
                String::new(),
                game_root.join("gta_sa.exe").display().to_string(),
                "-n".to_string(),
                "4".to_string(),
                "127.0.0.1".to_string(),
            ],
        )
        .fixture("set launch args");
        let started = Instant::now();

        prepare_run(
            &game_root,
            "default",
            PrepareRunOptions {
                launch: true,
                ..Default::default()
            },
        )
        .fixture("launch");

        assert!(
            started.elapsed() >= Duration::from_secs(2),
            "the run was cleaned up {:?} after the launch, before the game closed",
            started.elapsed()
        );
        assert!(!game_root.join("modloader").join("m").join("m.txt").exists(), "and it was cleaned up");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }
