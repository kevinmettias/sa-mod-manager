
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
        fs::create_dir_all(&profile_dir).expect("create fixture");
        let save = profile_dir.join("SGTA50015");
        fs::write(&save, b"save-data").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::GtaV),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: SAMPLE_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a GTA V snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "Profiles/abc123/SGTA50015"));

        fs::write(&save, b"changed").expect("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced).expect("restore");
        assert_eq!(fs::read(&save).expect("read restored"), b"save-data");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
