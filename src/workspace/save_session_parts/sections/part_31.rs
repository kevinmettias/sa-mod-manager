
    #[test]
    fn recovery_finishes_a_restore_without_recapturing_the_mixture()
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
        fs::write(live.join("GTASAsf1.b"), b"progress").fixture("progress");
        let captured = capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "managed session end",
            source: "session",
            make_active: true,
            options: CaptureOptions::default(),
        })
        .fixture("capture");
        let mut record = read_session(&root, &session.session_id).fixture("read");
        record.revisions.result = Some(captured.id.clone());
        record.state = "captured".to_string();
        write_session(&root, &record).fixture("stage captured");
        // A crash during restore left a mixture of captured and pre-session files.
        fs::write(live.join("GTASAsf1.b"), b"partial").fixture("partial restore");
        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(
            reports[0].recovered_revision.as_deref(),
            Some(captured.id.as_str())
        );
        assert!(reports[0].live_restored);
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(
            index.revisions.iter().all(|revision| revision.source != "recovered"),
            "the partial restore is not captured as game progress"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
