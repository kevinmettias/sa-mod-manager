
    #[test]
    fn ending_refuses_while_the_game_process_is_alive()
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
            .fixture("record live pid");
        let error = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore)
            .expect_err("ending must not touch saves while the game runs");
        assert!(
            format!("{error}").contains("still running"),
            "{error}"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
