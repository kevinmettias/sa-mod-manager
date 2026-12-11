
    #[test]
    fn identical_files_share_an_object_and_gc_keeps_referenced_objects()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "a.save", b"same");
        write_save(&live, "b.save", b"same");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).expect("create");
        let object_count = fs::read_dir(save_objects_root(&root))
            .expect("objects")
            .count();
        assert_eq!(object_count, 1);

        // An unreferenced object older than the grace period is reported and
        // removed; the used one stays.
        let orphan = save_object_path(&root, "deadbeef");
        fs::write(&orphan, b"orphan").expect("orphan");
        fs::File::options()
            .write(true)
            .open(&orphan)
            .expect("open orphan")
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(SAMPLE_AGE_SECS))
            .expect("age orphan");
        let dry = prune_save_objects(&root, DryRun::Check).expect("dry run");
        assert_eq!(dry.removed, 0);
        assert_eq!(dry.objects, SAMPLE_FILE_COUNT);
        let pruned = prune_save_objects(&root, DryRun::Apply).expect("prune");
        assert_eq!(pruned.removed, 1);
        assert!(!orphan.exists());
        let remaining = fs::read_dir(save_objects_root(&root))
            .expect("objects")
            .count();
        assert_eq!(remaining, 1);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
