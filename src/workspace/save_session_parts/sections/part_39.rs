
    #[test]
    fn a_failed_launch_still_captures_and_restores()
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
                adapter: None,
                backend: "environment",
                roots: &roots,
                accept_external: false,
                allow_cloud: true,
            },
            |_session_id| -> Result<(), AppError> {
                Err(AppError::Tool("the environment is missing".to_string()))
            },
        )
        .expect("session started");
        assert!(outcome.run.is_err());
        let ended = outcome.ended.expect("session finalized");
        assert!(ended.live_restored);
        assert_eq!(fs::read(live.join("GTASAsf1.b")).expect("read"), b"pre");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
