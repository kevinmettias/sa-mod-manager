
    #[test]
    fn ending_a_session_releases_its_root_locks()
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
        let lock_path = root_lock_path(&root_lock_directory(&root), &live);
        assert!(lock_path.is_file(), "begin holds the root lock");
        end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        assert!(!lock_path.is_file(), "end releases the root lock");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
