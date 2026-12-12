
    #[test]
    fn external_changes_are_refused_then_preserved_when_accepted()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        // Simulate an outside change: the set's last_live still says "pre".
        fs::write(live.join("GTASAsf2.b"), b"outside").fixture("write outside");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let error = begin_save_session(BeginSaveSession {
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
        .expect_err("external change");
        assert!(format!("{error}").contains("outside the manager"));

        let session = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: true,
            allow_cloud: true,
        })
        .fixture("accepted");
        assert!(!session.external_changes.is_empty());
        let index = read_save_set_index(&root, "main").fixture("index");
        assert!(index
            .revisions
            .iter()
            .any(|revision| revision.source == "external"));
        end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
