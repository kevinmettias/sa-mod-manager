
    #[test]
    fn imports_a_runtime_snapshot_as_a_labelled_revision()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"live");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let snapshot = root.join("runtime-snapshot");
        fs::create_dir_all(&snapshot).fixture("snapshot");
        fs::write(snapshot.join("GTASAsf1.b"), b"checkpoint").fixture("file");
        let imported = import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &snapshot,
            reason: "runtime checkpoint",
            source_label: "runtime",
            label: Some("Before Mission 12"),
            tags: &["checkpoint".to_string()],
            provider: Some("runtime"),
            format: Some("mission-checkpoint"),
            make_active: true,
        })
        .fixture("import");
        assert_eq!(imported.source, "runtime");
        assert_eq!(imported.label.as_deref(), Some("Before Mission 12"));
        assert_eq!(imported.capture_provider.as_deref(), Some("runtime"));
        assert_eq!(imported.capture_format.as_deref(), Some("mission-checkpoint"));
        let index = read_save_set_index(&root, "main").fixture("index");
        assert_eq!(index.active.as_deref(), Some(imported.id.as_str()));

        let target = root.join("target");
        let targets = [SaveRootSource {
            label: "saves",
            path: &target,
        }];
        materialize_revision(&root, "main", &imported.id, &targets).fixture("materialize");
        assert_eq!(fs::read(target.join("GTASAsf1.b")).fixture("read"), b"checkpoint");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
