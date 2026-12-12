
    #[test]
    fn a_set_created_empty_does_not_flag_the_shared_saves_as_outside_changes()
    {
        // An empty set recorded the live folder as empty although it held
        // the shared saves, so its first launch reported every shared save as
        // "changed outside the manager": the CLI refused (and could not
        // re-create the now existing set), and accepting stored the shared
        // saves in the new, supposedly empty set.
        let SessionFixture { root, live } = fixture();
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "fresh", None, NewSaveSetSource::Empty(&roots))
            .fixture("create an empty set over a folder holding shared saves");

        let preflight = preflight_save_session(SessionPreflight {
        game_root: &root,
        save_set: "fresh",
        revision: None,
        roots: &roots,
        profile: Some("p"),
    })
            .fixture("preflight");
        assert!(
            preflight.external_changes.is_empty(),
            "the shared saves are not this set's outside changes: {:?}",
            preflight.external_changes
        );
        begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "fresh",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("the first launch of an empty set proceeds");
        assert!(!live.join("GTASAsf1.b").exists(), "the empty set is what is live now");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
