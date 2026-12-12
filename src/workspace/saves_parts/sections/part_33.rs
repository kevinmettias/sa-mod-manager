    #[test]
    fn a_snapshot_cannot_restore_a_file_outside_the_save_folder()
    {
        // Each file a snapshot restores is named by its manifest, and a
        // restore accepts any snapshot folder by path. A name such as
        // `../escaped.txt` was joined onto the save folder as it stood, so a
        // hand-edited or received snapshot wrote wherever it named: a
        // startup folder, say, instead of a save slot. On Windows the copy
        // happened to fail on the `..` (verbatim paths do not resolve it);
        // elsewhere it wrote the file.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-escape-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let backup_root = root.join("backups");
        let directory = backup_root.join("crafted");
        fs::create_dir_all(&save_root).fixture("create fixture");
        fs::create_dir_all(&directory).fixture("create fixture");
        let payload = backup_root.join("escaped.txt");
        fs::write(&payload, b"payload").fixture("write fixture");
        let snapshot = SaveSnapshot {
            version: 1,
            id: "crafted".to_string(),
            created_unix: unix_now(),
            profile: "p".to_string(),
            reason: "test".to_string(),
            directory: directory.display().to_string(),
            files: vec![SnapshotFile {
                name: "../escaped.txt".to_string(),
                // literal: allow: the fixture value is the specimen under judgment
                bytes: 7,
                sha256: sha256_file(&payload).fixture("hash"),
                mtime_unix: 0,
            }],
            // literal: allow: the fixture value is the specimen under judgment
            total_bytes: 7,
            save_root: None,
        };
        write_snapshot_manifest(&snapshot).fixture("write manifest");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: backup_root.clone(),
            retention: SAMPLE_DEFAULT_RETENTION,
        };

        let err = restore_save_snapshot(&root, &policy, &directory.display().to_string(), ForceMode::Forced)
            .expect_err("a file outside the save folder is refused");
        assert!(err.to_string().contains("outside the save folder"), "{err}");
        assert!(!root.join("escaped.txt").exists(), "nothing is written outside the save folder");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
