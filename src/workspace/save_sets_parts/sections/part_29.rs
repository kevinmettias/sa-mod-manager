
    #[test]
    fn a_corrupt_object_refuses_before_touching_the_target()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let index = read_save_set_index(&root, "main").fixture("index");
        let revision = &index.revisions[0];
        let object = save_object_path(&root, &revision.roots[0].files[0].sha256);
        fs::write(&object, b"corrupted").fixture("corrupt the object store copy");

        let target = root.join("target");
        fs::create_dir_all(&target).fixture("target");
        fs::write(target.join("GTASAsf1.b"), b"existing").fixture("existing save");
        fs::write(target.join("keep.txt"), b"unrelated").fixture("unrelated file");
        let error = materialize_revision(
            &root,
            "main",
            &revision.id,
            &[SaveRootSource {
                label: "saves",
                path: &target,
            }],
        )
        .expect_err("a corrupt object must refuse the restore");
        assert!(
            format!("{error}").contains("does not match its manifest hash"),
            "{error}"
        );
        assert_eq!(
            fs::read(target.join("GTASAsf1.b")).fixture("existing save"),
            b"existing",
            "the target is untouched when preflight fails"
        );
        assert!(
            target.join("keep.txt").exists(),
            "nothing is deleted before every source is verified"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
