
    #[test]
    fn object_gc_keeps_the_objects_of_a_capture_still_in_flight()
    {
        // A capture stores its objects before its revision reaches the index.
        // GC treated every object no indexed revision names as unused, so one
        // running alongside a session end trashed the new objects and the
        // revision committed pointing at missing files. Fresh orphan revision
        // directories were already kept for a live writer; their objects must
        // be too, including an old object the capture reuses.
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"indexed");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");

        let fresh_source = root.join("in-flight.b");
        fs::write(&fresh_source, b"new progress").fixture("write source");
        let fresh_hash = sha256_file(&fresh_source).fixture("hash");
        ensure_save_object(&root, &fresh_source, &fresh_hash).fixture("store a fresh object");

        let reused_source = root.join("reused.b");
        fs::write(&reused_source, b"older content").fixture("write source");
        let reused_hash = sha256_file(&reused_source).fixture("hash");
        ensure_save_object(&root, &reused_source, &reused_hash).fixture("store");
        let object_path = save_object_path(&root, &reused_hash);
        fs::File::options()
            .write(true)
            .open(object_path)
            .fixture("open object")
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(SAMPLE_AGE_SECS))
            .fixture("age the object");
        ensure_save_object(&root, &reused_source, &reused_hash).fixture("the capture reuses it");

        prune_save_objects(&root, DryRun::Apply).fixture("gc alongside the capture");

        assert!(save_object_path(&root, &fresh_hash).is_file(), "the fresh object is kept");
        assert!(save_object_path(&root, &reused_hash).is_file(), "the reused object is kept");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
