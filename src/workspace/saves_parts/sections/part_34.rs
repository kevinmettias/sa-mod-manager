
    #[test]
    fn a_launch_after_saves_return_to_an_older_state_takes_a_fresh_snapshot()
    {
        // A launch skips its snapshot when the saves are unchanged since the
        // latest one. Any older snapshot with the same saves was reused, so
        // after the saves went back to an earlier state (a restore) the
        // backup of what this session starts from was the oldest snapshot,
        // the first retention removes.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-reuse-latest-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let saves = root.join("saves");
        fs::create_dir_all(&saves).fixture("create fixture");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(saves.clone()),
            backup_dir: root.join("backups"),
            // literal: allow: the fixture value is the specimen under judgment
            retention: 2,
        };
        fs::write(saves.join("GTASAsf1.b"), b"one").fixture("write save");
        let first = snapshot_saves(&root, "p", &policy, "launch")
            .fixture("snapshot")
            .fixture("a snapshot");
        fs::write(saves.join("GTASAsf1.b"), b"two").fixture("write save");
        snapshot_saves(&root, "p", &policy, "launch").fixture("snapshot");
        fs::write(saves.join("GTASAsf1.b"), b"one").fixture("the saves go back");

        let third = snapshot_saves(&root, "p", &policy, "launch")
            .fixture("snapshot")
            .fixture("a snapshot");

        assert_ne!(third.id, first.id, "the latest snapshot holds other saves, so a new one is taken");
        assert!(
            Path::new(&third.directory).join("GTASAsf1.b").is_file(),
            "the saves this session starts from are kept by retention"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    #[test]
    fn retention_keeps_the_later_of_two_snapshots_from_one_second()
    {
        // Snapshot ids end in a per-process sequence. A same-second tie was
        // broken by comparing ids as text, where `-10` sorts before `-9`, so
        // retention removed the newer snapshot and kept the older.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-prune-order-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let backups = root.join("backups");
        for sequence in retention_keeps_the_later_of_two_snapshots_from_one_second_cases()
        {
            let id = format!("save-p-1700000000-42-{sequence}");
            let directory = backups.join(&id);
            fs::create_dir_all(&directory).fixture("create fixture");
            write_snapshot_manifest(&SaveSnapshot {
                version: 1,
                id,
                // literal: allow: the fixture value is the specimen under judgment
                created_unix: 1_700_000_000,
                profile: "p".to_string(),
                reason: "launch".to_string(),
                directory: directory.display().to_string(),
                files: Vec::new(),
                total_bytes: 0,
                save_root: None,
            })
            .fixture("write manifest");
        }

        let scope = SnapshotScope { backup_dir: &backups, profile: "p", save_root: None };
        prune_snapshots(&scope, 1, None).fixture("prune");

        assert!(backups.join("save-p-1700000000-42-10").is_dir(), "the later snapshot is kept");
        assert!(!backups.join("save-p-1700000000-42-9").exists(), "the earlier one is removed");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `retention_keeps_the_later_of_two_snapshots_from_one_second`, declared apart from the logic that reads them.
    fn retention_keeps_the_later_of_two_snapshots_from_one_second_cases() -> Vec<&'static str>
    {
        return vec!["9", "10"];
    }