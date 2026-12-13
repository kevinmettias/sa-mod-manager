    #[cfg(windows)]
    #[test]
    fn a_managed_session_ends_after_the_game_a_launcher_handed_off_to()
    {
        // A session ended as soon as the process it started exited. GTA V's
        // executable started directly, or a game Steam restarts, exits at once
        // while the game runs on: the session captured and put the player's own
        // saves back, and the game then saved its progress over them.
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let save = live.join("GTASAsf1.b");
        let mut game = None;
        let outcome = run_managed_save_session(
            BeginSaveSession {
                game_root: &root,
                save_set: "main",
                revision: None,
                profile: "p",
                adapter: Some("gta-sa"),
                backend: "native",
                roots: &roots,
                accept_external: false,
                allow_cloud: true,
            },
            |_session_id| -> Result<(), AppError> {
                game = Some(handed_off_game(
                    &root,
                    &format!("ping -n 3 127.0.0.1 >nul & echo progress> {}", save.display()),
                ));
                return Ok(());
            },
        )
        .fixture("the session runs");
        game.take().fixture("the game started").wait().fixture("the game closes");

        let ended = outcome.ended.fixture("the session ends");
        assert!(ended.live_restored);
        assert_eq!(fs::read(&save).fixture("read the live save"), b"pre", "the player's own save is untouched");
        let progress = root.join("progress.b");
        fs::write(&progress, b"progress\r\n").fixture("the progress the game wrote");
        let progress_hash = sha256_file(&progress).fixture("hash the progress");
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index.revisions.iter().any(|revision| {
                revision.source == "session"
                    && revision
                        .roots
                        .iter()
                        .any(|root| root.files.iter().any(|file| file.path == "GTASAsf1.b" && file.sha256 == progress_hash))
            }),
            "the game's progress is captured into the set"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[cfg(windows)]
    #[test]
    fn a_session_is_not_ended_while_a_game_of_its_install_runs()
    {
        // Ending or recovering a session checked only the process it started,
        // so a game that process handed off to could still be writing saves.
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: Some("gta-sa"),
            backend: "native",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        let mut game = handed_off_game(&root, "ping -n 4 127.0.0.1 >nul");

        let refused = end_save_session(&root, None, LiveSaves::Restore);
        game.wait().fixture("the game closes");

        assert!(refused.is_err(), "the session waits for the game: {refused:?}");
        end_save_session(&root, None, LiveSaves::Restore).fixture("end once the game has closed");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// A stand-in game under the install: a copy of the shell named like the
    /// game, running `script`, as a launcher that handed off would leave it.
    #[cfg(windows)]
    fn handed_off_game(root: &Path, script: &str) -> std::process::Child
    {
        use std::os::windows::process::CommandExt;
        let game = root.join("gta_sa.exe");
        if !game.is_file()
        {
            let shell = std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
            fs::copy(&shell, &game).fixture("the stand-in game");
        }
        return std::process::Command::new(&game)
            .raw_arg(format!("/C \"{script}\""))
            .stdout(std::process::Stdio::null())
            .spawn()
            .fixture("start the stand-in game");
    }
