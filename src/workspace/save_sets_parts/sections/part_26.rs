
    #[test]
    fn validates_declared_artifact_formats_before_linking()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let revision = read_save_set_index(&root, "main").fixture("index").revisions[0]
            .id
            .clone();
        let trace = root.join("run.toml");
        fs::write(
            &trace,
            "profile = \"Gamepad\"\n[[arrivals]]\nat = \"1\"\n[arrivals.token]\nJump = {}\n",
        )
        .fixture("trace");
        let artifact = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("xvpe-input-trace"),
                path: &trace,            },
        )
        .fixture("valid trace");
        assert_eq!(artifact.format_valid, Some(true));
        assert!(artifact.format_notes.is_empty());
        let stored = read_save_set_index(&root, "main").fixture("index");
        assert_eq!(
            stored.revisions[0].linked_artifacts[0].format.as_deref(),
            Some("xvpe-input-trace")
        );

        let broken = root.join("broken.toml");
        fs::write(
            &broken,
            "profile = \"Gamepad\"\n[[arrivals]]\nat = \"2\"\n[arrivals.token]\nJump = {}\n[[arrivals]]\nat = \"1\"\n[arrivals.token]\nFire = {}\n",
        )
        .fixture("broken trace");
        let error = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "input-lab",
                format: Some("xvpe-input-trace"),
                path: &broken,            },
        )
        .expect_err("backwards trace");
        assert!(format!("{error}").contains("backwards"), "{error}");

        use std::io::Write;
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
        writer.write_all(&[0u8; MD5_BYTES]).fixture("memory");
        writer.finish().fixture("finish state");
        let artifact = link_save_artifact(
            &SaveRevisionTarget {
                game_root: &root,
                set: "main",
                revision_id: &revision,
            },
            &SaveArtifactLink {
                provider: "emulator",
                format: None,
                path: &state,            },
        )
        .fixture("emulator state");
        assert_eq!(artifact.format.as_deref(), Some("pcsx2-p2s"));
        assert_eq!(artifact.format_valid, Some(true));
        assert!(
            artifact
                .format_notes
                .iter()
                .any(|note| note.contains("validated PCSX2")),
            "{:?}",
            artifact.format_notes
        );
        assert!(
            artifact
                .format_notes
                .iter()
                .any(|note| note.contains("opaque machine state")),
            "{:?}",
            artifact.format_notes
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
