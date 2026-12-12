
    #[test]
    fn an_interrupted_vfs_session_recovers_progress_and_restores_live()
    {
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
            backend: "vfs",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        // The game writes progress, then the manager (or the machine) dies
        // before the session can be ended.
        fs::write(live.join("GTASAsf1.b"), b"progress").fixture("write");
        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(reports.len(), 1);
        assert!(reports[0].live_restored);
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index.revisions.iter().any(|revision| revision.source == "recovered"),
            "recovery captures the progress the game wrote"
        );
        assert_eq!(
            fs::read(live.join("GTASAsf1.b")).fixture("read"),
            b"pre",
            "recovery restores the pre-session live set"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
