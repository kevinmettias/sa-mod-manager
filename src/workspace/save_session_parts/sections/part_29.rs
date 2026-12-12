
    #[test]
    fn ending_a_session_that_never_ran_the_game_does_not_capture_its_live_saves()
    {
        // Recovery captures only a `materialized` session: in `prepared` the
        // set's saves never reached the live folder (or reached it partly),
        // and mid-restore the live folder is a mixture. `end` accepted every
        // unfinalized state and made those live files the set's new active
        // revision, overwriting the profile's progression with shared saves.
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
        let active_before = read_save_set_index(&root, "main").fixture("index").active;
        fs::write(live.join("GTASAsf1.b"), b"shared player's save").fixture("partial");
        let mut record = read_session(&root, &session.session_id).fixture("read");
        record.state = "prepared".to_string();
        write_session(&root, &record).fixture("write prepared");

        let refused = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore);
        assert!(
            refused.as_ref().is_err_and(|err| err.to_string().contains("recover")),
            "end refuses and names recover: {:?}",
            refused.map(|end| end.captured_revision)
        );
        assert_eq!(
            read_save_set_index(&root, "main").fixture("index").active,
            active_before,
            "the set's active revision is untouched"
        );
        let reports = recover_save_sessions(&root).fixture("recover finishes it");
        assert!(reports[0].recovered_revision.is_none());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
