
    #[test]
    fn a_restore_failure_leaves_the_session_recoverable()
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
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        // Simulate a lost pre-session snapshot file.
        let pre = pre_root_directory(&root, &session.session_id, 0);
        fs::remove_file(pre.join("GTASAsf1.b")).fixture("remove pre snapshot");
        let error = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore)
            .expect_err("restore failure");
        assert!(format!("{error}").contains("restored"));
        let stored = read_session(&root, &session.session_id).fixture("session");
        assert_eq!(stored.state, "restore-failed");
        assert!(stored.revisions.result.is_some());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
