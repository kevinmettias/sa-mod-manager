
    #[test]
    fn gta_v_snapshots_restore_profile_subfolders()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-v-snapshot-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let profile_dir = save_root.join("Profiles").join("abc123");
        fs::create_dir_all(&profile_dir).fixture("create fixture");
        let save = profile_dir.join("SGTA50015");
        fs::write(&save, b"save-data").fixture("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::GtaV),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: SAMPLE_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .fixture("snapshot")
            .fixture("a GTA V snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "Profiles/abc123/SGTA50015"));

        fs::write(&save, b"changed").fixture("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced).fixture("restore");
        assert_eq!(fs::read(&save).fixture("read restored"), b"save-data");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
