
    #[test]
    fn diffs_two_revisions_by_path()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        write_save(&live, "GTASAsf2.b", b"two");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let first = read_save_set_index(&root, "main").fixture("index").revisions[0]
            .id
            .clone();
        write_save(&live, "GTASAsf1.b", b"one changed");
        fs::remove_file(live.join("GTASAsf2.b")).fixture("delete");
        write_save(&live, "GTASAsf3.b", b"three");
        let second =
            capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "second attempt",
            source: "session",
            make_active: true,
            options: CaptureOptions::default(),
        })
                .fixture("capture");
        let diff = diff_save_revisions(&root, "main", &first, &second.id).fixture("diff");
        assert_eq!(diff.files.added, 1);
        assert_eq!(diff.files.removed, 1);
        assert_eq!(diff.files.changed, 1);
        assert_eq!(diff.files.unchanged, 0);
        let root_diff = &diff.roots[0];
        assert_eq!(root_diff.label, "saves");
        assert_eq!(root_diff.added[0].path, "GTASAsf3.b");
        assert_eq!(root_diff.removed[0].path, "GTASAsf2.b");
        assert_eq!(root_diff.changed[0].path, "GTASAsf1.b");
        assert_ne!(
            root_diff.changed[0].from_sha256,
            root_diff.changed[0].to_sha256
        );

        let same = diff_save_revisions(&root, "main", &second.id, &second.id).fixture("self diff");
        assert_eq!(same.files.added + same.files.removed + same.files.changed, 0);
        assert_eq!(same.files.unchanged, SAMPLE_FILE_COUNT);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
