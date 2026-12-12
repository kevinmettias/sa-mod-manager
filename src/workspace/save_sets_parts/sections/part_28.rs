
    #[test]
    fn gc_moves_an_unindexed_old_revision_directory_to_trash()
    {
        let root = fixture();
        let live = root.join("live");
        write_save(&live, "GTASAsf1.b", b"one");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let orphan = revision_directory(&root, "main", "interrupted-capture");
        fs::create_dir_all(orphan.join("roots").join("0")).fixture("orphan dir");
        let file = orphan.join("roots").join("0").join("GTASAsf9.b");
        fs::write(&file, b"partial").fixture("orphan file");
        fs::File::options()
            .write(true)
            .open(&file)
            .fixture("open orphan")
            .set_modified(SystemTime::now() - Duration::from_secs(SAMPLE_AGE_SECS))
            .fixture("age orphan");
        let indexed = read_save_set_index(&root, "main").fixture("index").revisions[0]
            .id
            .clone();

        let report = prune_save_objects(&root, DryRun::Apply).fixture("prune");
        assert_eq!(report.orphan_revisions, 1);
        assert!(!orphan.exists());
        assert!(
            revision_directory(&root, "main", &indexed).exists(),
            "an indexed revision is never touched"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
