
    #[test]
    fn recovery_from_a_prepared_session_restores_without_capturing()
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
        // A materialize that failed after touching live files; no game ran.
        fs::write(live.join("GTASAsf1.b"), b"partial-materialize").fixture("partial");
        let mut record = read_session(&root, &session.session_id).fixture("read");
        record.state = "prepared".to_string();
        write_session(&root, &record).fixture("write prepared");
        let reports = recover_save_sessions(&root).fixture("recover");
        assert!(reports[0].live_restored);
        assert!(reports[0].recovered_revision.is_none());
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index.revisions.iter().all(|revision| revision.source != "recovered"),
            "a failed materialize is not captured as game progress"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
