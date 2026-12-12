
    #[test]
    fn creates_captures_and_materializes_a_set()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        write_save(&live, "GTASAsf2.b", b"two");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let created = create_save_set(
            &root,
            "main",
            Some("main campaign"),
            NewSaveSetSource::Live(&roots),
        )
        .fixture("create");
        assert_eq!(created.revisions, 1);

        // A capture reflects a deletion but the old revision keeps the file.
        fs::remove_file(live.join("GTASAsf2.b")).fixture("delete save");
        write_save(&live, "GTASAsf1.b", b"one-updated");
        let captured = capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "after a session",
            source: "session",
            make_active: true,
            options: CaptureOptions::default(),
        })
            .fixture("capture");
        assert_eq!(captured.file_count, 1);
        let index = read_save_set_index(&root, "main").fixture("index");
        let first = &index.revisions[0];
        assert_eq!(first.file_count, SAMPLE_FILE_COUNT);
        // Content lives in the shared object store, not per-revision copies.
        assert!(save_objects_root(&root).is_dir());
        assert!(!revision_directory(&root, "main", &first.id)
            .join("roots")
            .exists());

        // Materialize the first revision into a different root.
        let target = root.join("target");
        let target_roots = [SaveRootSource {
            label: "saves",
            path: &target,
        }];
        materialize_revision(&root, "main", &first.id, &target_roots).fixture("materialize");
        assert_eq!(fs::read(target.join("GTASAsf2.b")).fixture("read"), b"two");
        assert_eq!(fs::read(target.join("GTASAsf1.b")).fixture("read"), b"one");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
