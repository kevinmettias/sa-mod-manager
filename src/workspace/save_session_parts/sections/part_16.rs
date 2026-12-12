
    #[test]
    fn recovery_captures_progress_when_the_shared_folder_started_empty()
    {
        // A fresh install (or a player who only plays managed) has an empty
        // shared save folder. Its pre-session snapshot holds no files, so no
        // snapshot directory was created and recovery took "no snapshot" to
        // mean "nothing to do": the session's progress never reached the
        // set, and the set's saves stayed live in the shared folder.
        let SessionFixture { root, live } = fixture();
        fs::remove_file(live.join("GTASAsf1.b")).fixture("empty the shared folder");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Empty(&roots))
            .fixture("create an empty set");
        begin_save_session(BeginSaveSession {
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
        fs::write(live.join("GTASAsf3.b"), b"progress").fixture("write progress");

        let reports = recover_save_sessions(&root).fixture("recover");
        assert_eq!(reports.len(), 1);
        assert!(
            reports[0].recovered_revision.is_some(),
            "the session's progress is captured: {:?}",
            reports[0].notes
        );
        assert!(reports[0].live_restored, "the shared folder is restored");
        let remaining: Vec<_> = fs::read_dir(&live).fixture("read live").flatten().collect();
        assert!(remaining.is_empty(), "the shared folder is empty again: {remaining:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
