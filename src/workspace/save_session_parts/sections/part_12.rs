
    #[test]
    fn begin_materializes_then_end_captures_and_restores()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        // Change the set's active revision by capturing a second state.
        fs::write(live.join("GTASAsf1.b"), b"vault").expect("write vault");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "vault state",
            source: "live",
            make_active: true,
            options: CaptureOptions::default(),
        }).expect("capture");
        fs::write(live.join("GTASAsf1.b"), b"pre").expect("restore pre");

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
        .expect("begin");
        assert_eq!(session.state, "materialized");
        assert_eq!(fs::read(live.join("GTASAsf1.b")).expect("read"), b"vault");
        fs::write(live.join("GTASAsf1.b"), b"progress").expect("game progress");
        record_session_game_exit(&root, &session.session_id, Some(0));

        let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).expect("end");
        assert!(ended.live_restored);
        assert_eq!(fs::read(live.join("GTASAsf1.b")).expect("read"), b"pre");
        let diff = ended.save_diff.expect("session diff");
        assert_eq!(diff.changed, 1, "the written save changed");
        assert_eq!(diff.added, 0);
        assert_eq!(diff.removed, 0);
        let stored = read_session(&root, &session.session_id).expect("read finalized");
        assert!(
            stored.result_diff.is_some(),
            "the progress summary is part of the session history"
        );
        assert_eq!(
            stored.game.exit_code,
            Some(0),
            "the game exit code is gameplay evidence"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
