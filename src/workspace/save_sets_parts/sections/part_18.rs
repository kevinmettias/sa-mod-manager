
    #[test]
    fn materialize_pairs_roots_by_label_when_reordered()
    {
        let root = fixture();
        let first = root.join("first");
        let second = root.join("second");
        write_save(&first, "a.save", b"one");
        write_save(&second, "b.save", b"two");
        let roots = [
            SaveRootSource {
                label: "first",
                path: &first,
            },
            SaveRootSource {
                label: "second",
                path: &second,
            },
        ];
        create_save_set(&root, "pair", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let index = read_save_set_index(&root, "pair").fixture("index");
        let active = find_revision(&index, None).fixture("active");

        let target_first = root.join("target-first");
        let target_second = root.join("target-second");
        // Supplied in the opposite order; labels decide the pairing.
        let targets = [
            SaveRootSource {
                label: "second",
                path: &target_second,
            },
            SaveRootSource {
                label: "first",
                path: &target_first,
            },
        ];
        materialize_revision(&root, "pair", &active.id, &targets).fixture("materialize");
        assert_eq!(fs::read(target_first.join("a.save")).fixture("read"), b"one");
        assert_eq!(fs::read(target_second.join("b.save")).fixture("read"), b"two");
        assert!(!target_first.join("b.save").exists());
        assert!(!target_second.join("a.save").exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
