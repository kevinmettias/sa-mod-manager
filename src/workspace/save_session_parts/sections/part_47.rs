    #[test]
    fn the_players_music_and_photos_stay_out_of_a_save_set()
    {
        // GTA San Andreas keeps the radio's `User Tracks` and the camera's
        // `Gallery` in the user-files folder beside the saves. A session
        // treated them as save state: a new song or photo refused the session
        // as changed outside the manager, materializing a set moved them out
        // for the whole play session, and accepting them copied the music
        // library into the vault.
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let media = [
            live.join("User Tracks").join("song.mp3"),
            live.join("Gallery").join("gallery1.jpg"),
        ];
        for file in &media
        {
            fs::create_dir_all(file.parent().fixture("media folder")).fixture("create media folder");
            fs::write(file, b"media").fixture("write media");
        }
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
        .fixture("begin while the player's media changed");
        for file in &media
        {
            assert!(file.is_file(), "{} stays during play", file.display());
        }
        fs::write(live.join("GTASAsf2.b"), b"progress").fixture("the game saves");
        end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");

        for file in &media
        {
            assert!(file.is_file(), "{} stays after the session", file.display());
        }
        let index = read_save_set_index(&root, "main").fixture("index");
        let captured_media: Vec<&str> = index
            .revisions
            .iter()
            .flat_map(|revision| revision.roots.iter())
            .flat_map(|root| root.files.iter().map(|file| file.path.as_str()))
            .filter(|path| path.starts_with("User Tracks/") || path.starts_with("Gallery/"))
            .collect();
        assert!(captured_media.is_empty(), "the vault holds no media: {captured_media:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
