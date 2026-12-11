
    #[test]
    fn saints_row2_snapshots_restore_bbsave_files()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr2-snapshot-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        fs::create_dir_all(&save_root).expect("create fixture");
        let save = save_root.join("_100.bbsave");
        fs::write(&save, b"save-data").expect("write fixture");
        fs::write(save_root.join("settings.dat"), b"settings").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::SaintsRow2),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: SAMPLE_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a Saints Row 2 snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "_100.bbsave"));
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "settings.dat"));

        fs::write(&save, b"changed").expect("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced).expect("restore");
        assert_eq!(fs::read(&save).expect("read restored"), b"save-data");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
