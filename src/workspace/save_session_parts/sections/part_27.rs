
    #[test]
    fn recovery_adopts_a_capture_recorded_before_the_crash()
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
        let capture_id = format!("session-{}-test", safe_name(&session.session_id));
        let captured = capture_save_set_with_options(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "managed session end",
            source: "session",
            make_active: true,
            options: CaptureOptions {
                parent_override: Some(&session.revision),
                revision_id: Some(&capture_id),
            },
        })
        .fixture("capture");
        assert_eq!(captured.id, capture_id);
        let before = read_save_set_index(&root, "main")
            .fixture("index")
            .revisions
            .len();

        // Crash after the capture was written but before the session journal
        // recorded the result.
        let mut record = read_session(&root, &session.session_id).fixture("read");
        record.state = "materialized".to_string();
        record.pending_capture_id = Some(capture_id.clone());
        write_session(&root, &record).fixture("write interrupted state");

        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(
            reports[0].recovered_revision.as_deref(),
            Some(capture_id.as_str())
        );
        assert_eq!(
            fs::read(live.join("GTASAsf1.b")).fixture("read"),
            b"pre",
            "the pre-session live set is restored"
        );
        let index = read_save_set_index(&root, "main").fixture("index");
        assert_eq!(
            index.revisions.len(),
            before,
            "the interrupted capture is adopted, not duplicated"
        );
        assert_eq!(
            index
                .revisions
                .iter()
                .filter(|revision| revision.id == capture_id)
                .count(),
            1
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
