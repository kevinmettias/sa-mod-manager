
    #[test]
    fn materializes_a_legacy_revision_that_predates_the_object_store()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"legacy");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let index = read_save_set_index(&root, "main").fixture("index");
        let revision = index.revisions[0].clone();
        // Simulate an older revision: files under roots/, no object.
        let object = save_object_path(&root, &revision.roots[0].files[0].sha256);
        fs::remove_file(&object).fixture("remove object");
        let legacy = revision_directory(&root, "main", &revision.id)
            .join("roots")
            .join("0");
        fs::create_dir_all(&legacy).fixture("legacy dir");
        fs::write(legacy.join("GTASAsf1.b"), b"legacy").fixture("legacy file");
        let target = root.join("target");
        let targets = [SaveRootSource {
            label: "saves",
            path: &target,
        }];
        materialize_revision(&root, "main", &revision.id, &targets).fixture("materialize");
        assert_eq!(
            fs::read(target.join("GTASAsf1.b")).fixture("read"),
            b"legacy"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
