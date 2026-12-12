
    #[test]
    fn a_second_session_is_refused_while_one_is_active()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let first = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("first");
        let error = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .expect_err("second session");
        assert!(format!("{error}").contains("active"));
        end_save_session(&root, Some(&first.session_id), LiveSaves::Restore).fixture("end first");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
