
    #[test]
    fn recovery_of_an_older_empty_session_without_a_snapshot_directory_still_captures()
    {
        // A session an earlier version began over an empty folder has no
        // snapshot directory at all; its recorded manifests say it was empty.
        let SessionFixture { root, live } = fixture();
        fs::remove_file(live.join("GTASAsf1.b")).fixture("empty the shared folder");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Empty(&roots))
            .fixture("create an empty set");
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
        fs::remove_dir_all(session_directory(&root, &session.session_id).join("pre"))
            .fixture("drop the snapshot directory an older version never wrote");
        fs::write(live.join("GTASAsf3.b"), b"progress").fixture("write progress");

        let reports = recover_save_sessions(&root).fixture("recover");
        assert!(reports[0].recovered_revision.is_some(), "{:?}", reports[0].notes);
        assert!(reports[0].live_restored);
        assert!(!live.join("GTASAsf3.b").exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
