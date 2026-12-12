
    #[test]
    fn an_explicit_capture_id_is_idempotent_until_the_saves_change()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let capture = |id: &str| {
            capture_save_set_with_options(CaptureRequest {
                game_root: &root,
                name: "main",
                roots: &roots,
                reason: "managed session end",
                source: "session",
                make_active: true,
                options: CaptureOptions {
                    parent_override: None,
                    revision_id: Some(id),
                },
            })
            .fixture("capture")
        };
        let first = capture("session-main-1");
        assert_eq!(first.id, "session-main-1");
        let before = read_save_set_index(&root, "main")
            .fixture("index")
            .revisions
            .len();
        let again = capture("session-main-1");
        assert_eq!(again.id, first.id, "the same capture is adopted");
        assert_eq!(
            read_save_set_index(&root, "main")
                .fixture("index")
                .revisions
                .len(),
            before,
            "adopting does not append a duplicate revision"
        );

        write_save(&live, "GTASAsf1.b", b"progress after the crash");
        let newer = capture("session-main-1");
        assert_ne!(
            newer.id, "session-main-1",
            "changed saves must become a new revision, not overwrite history"
        );
        assert_eq!(
            read_save_set_index(&root, "main")
                .fixture("index")
                .revisions
                .len(),
            before + 1
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
