
    #[test]
    fn supports_multiple_roots()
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
        assert_eq!(active.roots.len(), SAMPLE_FILE_COUNT);
        assert_eq!(active.roots[0].label, "first");
        assert_eq!(active.roots[1].label, "second");

        let target_first = root.join("target-first");
        let target_second = root.join("target-second");
        let targets = [
            SaveRootSource {
                label: "first",
                path: &target_first,
            },
            SaveRootSource {
                label: "second",
                path: &target_second,
            },
        ];
        materialize_revision(&root, "pair", &active.id, &targets).fixture("materialize");
        assert_eq!(fs::read(target_first.join("a.save")).fixture("read"), b"one");
        assert_eq!(fs::read(target_second.join("b.save")).fixture("read"), b"two");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
