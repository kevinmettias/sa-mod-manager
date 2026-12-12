
    #[test]
    fn a_session_captures_from_the_revision_it_launched()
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
        // Another capture moves the set's active revision while the game runs.
        let elsewhere =
            capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "elsewhere",
            source: "live",
            make_active: true,
            options: CaptureOptions::default(),
        }).fixture("rev2");
        let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        let index = read_save_set_index(&root, "main").fixture("index");
        let captured = index
            .revisions
            .iter()
            .find(|revision| revision.id == ended.captured_revision)
            .fixture("captured revision");
        assert_eq!(
            captured.parent.as_deref(),
            Some(session.revision.as_str()),
            "the parent is the launched revision, not whatever became active meanwhile"
        );
        assert_ne!(captured.parent.as_deref(), Some(elsewhere.id.as_str()));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
