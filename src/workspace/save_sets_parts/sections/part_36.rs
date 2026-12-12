
    #[test]
    fn diff_reports_semantic_save_progress()
    {
        let root = fixture();
        let live = root.join("live");
        fs::create_dir_all(&live).fixture("live");
            let sample_save_bytes_value_8 =
            super::super::save_inspect::sample_save_bytes(OLD_MONEY, OLD_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value_8,
        )
        .fixture("first save");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
        let first = read_save_set_index(&root, "main").fixture("index").revisions[0]
            .id
            .clone();
            let sample_save_bytes_value_7 =
            super::super::save_inspect::sample_save_bytes(NEW_MONEY, NEW_MISSIONS);
        fs::write(
            live.join("GTASAsf2.b"),sample_save_bytes_value_7,
        )
        .fixture("second save");
        let second = capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "progress",
            source: "session",
            make_active: true,
            options: CaptureOptions::default(),
        })
            .fixture("capture");
        let diff = diff_save_revisions(&root, "main", &first, &second.id).fixture("diff");
        assert_eq!(
            diff.from_save.as_ref().and_then(|save| save.money),
            Some(i64::from(OLD_MONEY))
        );
        assert_eq!(diff.to_save.as_ref().and_then(|save| save.money), Some(i64::from(NEW_MONEY)));
        assert_eq!(
            diff.to_save.as_ref().and_then(|save| save.missions),
            Some(NEW_MISSIONS)
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
