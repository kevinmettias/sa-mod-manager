
    #[test]
    fn in_game_deletions_are_mirrored_in_the_active_set_and_kept_in_history()
    {
        let SessionFixture { root, live } = fixture();
        fs::write(live.join("GTASAsf2.b"), b"keep").fixture("write");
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
        // The game deletes one save and writes a new one during the session.
        fs::remove_file(live.join("GTASAsf1.b")).fixture("delete");
        fs::write(live.join("GTASAsf3.b"), b"new").fixture("new");
        let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        assert!(ended.live_restored);

        let index = read_save_set_index(&root, "main").fixture("index");
        let active = index.active.clone().fixture("active");
        let revision = index
            .revisions
            .iter()
            .find(|revision| revision.id == active)
            .fixture("active revision");
        let paths = revision
            .roots
            .iter()
            .flat_map(|root| root.files.iter().map(|file| file.path.as_str()))
            .collect::<Vec<_>>();
        assert!(paths.contains(&"GTASAsf2.b"));
        assert!(paths.contains(&"GTASAsf3.b"));
        assert!(!paths.contains(&"GTASAsf1.b"), "the active set mirrors the deletion");
        assert!(
            index.revisions.iter().any(|revision| {
                revision.id != active
                    && revision
                        .roots
                        .iter()
                        .any(|root| root.files.iter().any(|file| file.path == "GTASAsf1.b"))
            }),
            "history keeps the deleted save"
        );
        // The pre-session live set is restored, so the in-game deletion does
        // not leak back into the live directory.
        assert!(live.join("GTASAsf1.b").is_file());
        assert!(!live.join("GTASAsf3.b").exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
