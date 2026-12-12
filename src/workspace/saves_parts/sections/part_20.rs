
    #[test]
    fn saints_row2_snapshots_restore_bbsave_files()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr2-snapshot-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        fs::create_dir_all(&save_root).fixture("create fixture");
        let save = save_root.join("_100.bbsave");
        fs::write(&save, b"save-data").fixture("write fixture");
        fs::write(save_root.join("settings.dat"), b"settings").fixture("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::SaintsRow2),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: SAMPLE_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .fixture("snapshot")
            .fixture("a Saints Row 2 snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "_100.bbsave"));
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "settings.dat"));

        fs::write(&save, b"changed").fixture("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced).fixture("restore");
        assert_eq!(fs::read(&save).fixture("read restored"), b"save-data");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
