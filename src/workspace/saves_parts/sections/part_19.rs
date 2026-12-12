
    #[test]
    fn saints_row3_snapshots_restore_remote_saves()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr3-snapshot-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("remote");
        fs::create_dir_all(&save_root).fixture("create fixture");
        let save = save_root.join("sr3save_00.sr3s_pc");
        fs::write(&save, b"save-data").fixture("write fixture");
        fs::write(save_root.join("savedir.sr3d_pc"), b"dir").fixture("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::SaintsRow3Remastered),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: SAMPLE_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .fixture("snapshot")
            .fixture("a Saints Row 3 snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "sr3save_00.sr3s_pc"));

        fs::write(&save, b"changed").fixture("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced).fixture("restore");
        assert_eq!(fs::read(&save).fixture("read restored"), b"save-data");
        let history = crate::workspace::saves_reconstruction::restore_history(&root);
        assert_eq!(history.len(), SAMPLE_COUNT);
        assert_eq!(history[0]["kind"], serde_json::json!("restore-started"));
        assert_eq!(history[1]["kind"], serde_json::json!("restored"));
        assert_eq!(history[0]["snapshot"], history[1]["snapshot"]);
        assert!(
            history[0]["safety_snapshot"].is_string(),
            "the pre-restore safety snapshot is recorded before copying"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
