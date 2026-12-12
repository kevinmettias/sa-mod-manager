
    #[test]
    fn captures_semantic_metadata_from_a_valid_save()
    {
        let root = fixture();
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("live");
            let sample_save_bytes_value_9 =
            super::super::save_inspect::sample_save_bytes(SAMPLE_MONEY, SAMPLE_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value_9,
        )
        .fixture("save file");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let index = read_save_set_index(&root, "main").fixture("index");
        let metadata = index.revisions[0]
            .save_metadata
            .as_ref()
            .fixture("save metadata");
        assert!(metadata.checksum_ok);
        assert_eq!(metadata.money, Some(i64::from(SAMPLE_MONEY)));
        assert_eq!(metadata.missions, Some(SAMPLE_MISSIONS));
        assert_eq!(metadata.slot, Some(SAMPLE_SLOT));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
