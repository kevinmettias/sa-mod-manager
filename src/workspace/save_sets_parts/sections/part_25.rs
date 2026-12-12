
    #[test]
    fn imports_a_single_emulator_state_file_as_a_machine_state_revision()
    {
        use std::io::Write;
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots))
            .fixture("set");
        let state = root.join("game.p2s");
        let file = fs::File::create(&state).fixture("state file");
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        writer
            .start_file("PCSX2 Savestate Version.id", options)
            .fixture("version entry");
        writer.write_all(b"2.0").fixture("version");
        writer
            .start_file("eeMemory.bin", options)
            .fixture("memory entry");
        writer.write_all(&[0u8; SHA256_BYTES]).fixture("memory");
        writer.finish().fixture("finish state");
        let original = fs::read(&state).fixture("state bytes");

        let revision = import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &state,
            reason: "emulator checkpoint",
            source_label: "emulator",
            label: Some("before the chase"),
            tags: &["emulator".to_string()],
            provider: Some("emulator"),
            format: None,
            make_active: true,
        })
        .fixture("import emulator state");
        assert_eq!(revision.capture_provider.as_deref(), Some("emulator"));
        assert_eq!(revision.capture_format.as_deref(), Some("pcsx2-p2s"));
        assert_eq!(revision.file_count, 1);
        assert_eq!(revision.roots[0].files[0].path, "game.p2s");
        let index = read_save_set_index(&root, "main").fixture("index");
        assert_eq!(index.active.as_deref(), Some(revision.id.as_str()));
        assert_eq!(fs::read(&state).fixture("state after"), original);
        let staging = state_directory(&root).join("import-staging");
        assert_eq!(
            fs::read_dir(&staging).map(|entries| entries.count()).unwrap_or(0),
            0,
            "the staging copy is removed after its objects are stored"
        );

        // A corrupt state is refused before anything is stored, and a
        // save-file/link artifact cannot masquerade as a one-file revision.
        let bad = root.join("bad.p2s");
        fs::write(&bad, b"not a zip").fixture("bad state");
        assert!(
            import_save_revision(ImportSaveRevision {
                game_root: &root,
                save_set: "main",
                source_root: &bad,
                reason: "bad",
                source_label: "emulator",
                label: None,
                tags: &[],
                provider: Some("emulator"),
                format: None,
                make_active: false,
            })
            .is_err()
        );
        let trace = root.join("run.toml");
        fs::write(&trace, b"profile = \"Gamepad\"\narrivals = []\n").fixture("trace");
        let error = import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &trace,
            reason: "trace",
            source_label: "input-lab",
            label: None,
            tags: &[],
            provider: Some("input-lab"),
            format: Some("xvpe-input-trace"),
            make_active: false,
        })
        .expect_err("an input recording is a linked artifact");
        assert!(format!("{error}").contains("single file"), "{error}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
