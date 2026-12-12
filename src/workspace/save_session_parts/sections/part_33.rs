
    #[test]
    fn recovery_refuses_while_the_game_process_is_alive()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let session = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        record_session_game_pid(&root, &session.session_id, std::process::id())
            .fixture("record the game process");
        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(reports.len(), 1);
        assert!(
            reports[0]
                .notes
                .iter()
                .any(|note| note.contains("still running")),
            "{:?}",
            reports[0].notes
        );
        assert!(!reports[0].live_restored);
        // The session is untouched and remains recoverable after the game exits.
        assert!(active_session(&root).is_some());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
