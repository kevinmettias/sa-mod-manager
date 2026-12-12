
    #[test]
    fn rejects_an_unknown_capture_provider()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"live");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let snapshot = root.join("snapshot");
        fs::create_dir_all(&snapshot).fixture("snapshot");
        fs::write(snapshot.join("GTASAsf1.b"), b"checkpoint").fixture("file");
        let error = import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &snapshot,
            reason: "unknown provider",
            source_label: "bogus",
            label: None,
            tags: &[],
            provider: Some("bogus"),
            format: None,
            make_active: false,
        })
        .expect_err("unknown provider must be refused");
        assert!(
            matches!(error, AppError::Usage(ref message) if message.contains("unknown capture provider")),
            "{error}"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
