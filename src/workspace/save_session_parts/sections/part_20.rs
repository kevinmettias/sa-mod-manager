
    #[test]
    fn a_session_coordinates_multiple_save_roots()
    {
        let SessionFixture { root, live } = fixture();
        let episodes = root.join("episodes");
        fs::create_dir_all(&episodes).fixture("episodes");
        fs::write(episodes.join("SLOT1.b"), b"episode-pre").fixture("episode save");
        let roots = [
            SaveRootSource {
                label: "saves",
                path: &live,
            },
            SaveRootSource {
                label: "episodes",
                path: &episodes,
            },
        ];
        create_save_set(&root, "both", None, NewSaveSetSource::Live(&roots))
            .fixture("create");
        let session = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "both",
            revision: None,
            profile: "p",
            adapter: Some("gta-iv"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
        // The game progresses in both roots.
        fs::write(live.join("GTASAsf1.b"), b"main-progress").fixture("main");
        fs::write(episodes.join("SLOT1.b"), b"episode-progress").fixture("episode");
        let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        assert!(ended.live_restored);
        // Both roots are restored to the pre-session state.
        assert_eq!(fs::read(live.join("GTASAsf1.b")).fixture("read"), b"pre");
        assert_eq!(
            fs::read(episodes.join("SLOT1.b")).fixture("read"),
            b"episode-pre"
        );
        // Both roots' progress is in the captured revision.
        let index = read_save_set_index(&root, "both").fixture("index");
        let active = index.active.fixture("active");
        let revision = index
            .revisions
            .iter()
            .find(|revision| revision.id == active)
            .fixture("revision");
        assert_eq!(revision.roots.len(), SAMPLE_ROOT_COUNT);
        let contents = revision
            .roots
            .iter()
            .flat_map(|root| root.files.iter().map(|file| file.path.as_str()))
            .collect::<Vec<_>>();
        assert!(contents.contains(&"GTASAsf1.b"));
        assert!(contents.contains(&"SLOT1.b"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
