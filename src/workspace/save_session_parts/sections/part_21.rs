
    #[test]
    fn a_game_crash_still_captures_and_restores()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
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
                fs::write(live.join("GTASAsf1.b"), b"crash-progress").fixture("write");
                Err(AppError::Tool("the game crashed".to_string()))
            },
        )
        .fixture("the session still finalizes");
        assert!(outcome.run.is_err());
        let ended = outcome.ended.fixture("ended");
        assert!(ended.live_restored);
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index.revisions.iter().any(|revision| {
                revision.source == "session"
                    && revision
                        .roots
                        .iter()
                        .any(|root| root.files.iter().any(|file| file.path == "GTASAsf1.b"))
            }),
            "progress written before the crash is captured"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
