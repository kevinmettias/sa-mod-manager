    /// How far past the quick-exit window the stand-in game session runs.
    const PAST_THE_WINDOW: std::time::Duration = std::time::Duration::from_millis(200);

    #[test]
    fn a_session_ends_as_soon_as_a_long_game_closes()
    {
        // The hand-off wait was told how long the game ran by a clock started
        // after it had closed. Every session read as a launcher that exited at
        // once, and waited the whole grace period (45 seconds) for a handed-off
        // game that was never coming before it captured and restored.
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let closed = std::cell::Cell::new(None);
        let outcome = run_managed_save_session(
            BeginSaveSession {
                game_root: &root,
                save_set: "main",
                revision: None,
                profile: "p",
                adapter: None,
                backend: "environment",
                roots: &roots,
                accept_external: false,
                allow_cloud: true,
            },
            |_session_id| -> Result<(), AppError> {
                // A game session longer than any launcher hand-off, then closed.
                std::thread::sleep(crate::game_launch::quick_exit_window() + PAST_THE_WINDOW); // flakiness: allow: the sleep is the game session whose length is under judgment
                closed.set(Some(std::time::Instant::now()));
                return Ok(());
            },
        )
        .fixture("session");

        let after_close = closed.get().fixture("the game closed").elapsed();
        assert!(outcome.ended.is_ok(), "the session ends");
        assert!(
            after_close < crate::game_launch::handoff_grace(),
            "the session ended {after_close:?} after the game closed"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
