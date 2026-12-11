
    #[test]
    fn recovery_captures_progress_and_restores_the_pre_session_set()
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
        .expect("begin");
        // The game writes a new save, then the manager "crashes".
        fs::write(live.join("GTASAsf3.b"), b"progress").expect("write progress");
        let reports = recover_save_sessions(&root).expect("recover");
        assert_eq!(reports.len(), 1);
        assert!(reports[0].live_restored);
        assert!(!live.join("GTASAsf3.b").exists());
        assert_eq!(fs::read(live.join("GTASAsf1.b")).expect("read"), b"pre");
        let index = read_save_set_index(&root, "main").expect("index");
        assert!(index
            .revisions
            .iter()
            .any(|revision| revision.id == reports[0].recovered_revision.clone().unwrap()));
        let recovered = read_session(&root, &session.session_id).expect("session");
        assert_eq!(recovered.state, "finalized");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
