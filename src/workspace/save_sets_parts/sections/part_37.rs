
    #[test]
    fn a_capture_interrupted_before_its_index_entry_can_be_retried()
    {
        // A session's capture id is fixed (`pending_capture_id`). A capture
        // that failed or was interrupted after creating its revision directory
        // but before the index recorded it left the directory behind, and
        // every retry with that id failed "save revision directory already
        // exists", so ending or recovering the session was blocked until gc
        // swept the orphan a day later.
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let orphan = revision_directory(&root, "main", "session-main-1");
        fs::create_dir_all(&orphan).fixture("leave an interrupted capture's directory");
        write_save(&live, "GTASAsf1.b", b"progress");

        let revision = capture_save_set_with_options(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "managed session end",
            source: "session",
            make_active: true,
            options: CaptureOptions {
                parent_override: None,
                revision_id: Some("session-main-1"),
            },
        })
        .fixture("the retried capture succeeds");
        assert_eq!(revision.id, "session-main-1");
        assert!(orphan.join("revision.json").is_file(), "the revision is written in full");
        let index = read_save_set_index(&root, "main").fixture("index");
        assert_eq!(index.active.as_deref(), Some("session-main-1"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
