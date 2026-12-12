
    #[test]
    fn session_diff_reports_semantic_progress()
    {
        let SessionFixture { root, live } = fixture();
            let sample_save_bytes_value_6 =
            super::super::save_inspect::sample_save_bytes(OLD_MONEY, OLD_MISSIONS);
        fs::write(
            live.join("GTASAsf1.b"),sample_save_bytes_value_6,
        )
        .fixture("first save");
        make_set(&root, &live);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let session = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("begin");
            let sample_save_bytes_value_5 =
            super::super::save_inspect::sample_save_bytes(NEW_MONEY, NEW_MISSIONS);
        fs::write(
            live.join("GTASAsf1.b"),sample_save_bytes_value_5,
        )
        .fixture("progress save");
        let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");
        let diff = ended.save_diff.fixture("session diff");
        assert_eq!(
            diff.from_save.as_ref().and_then(|save| save.money),
            Some(i64::from(OLD_MONEY))
        );
        assert_eq!(
            diff.to_save.as_ref().and_then(|save| save.money),
            Some(i64::from(NEW_MONEY))
        );
        assert_eq!(
            diff.to_save.as_ref().and_then(|save| save.missions),
            Some(NEW_MISSIONS)
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
