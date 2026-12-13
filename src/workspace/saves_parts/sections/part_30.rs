
    #[test]
    fn one_profiles_retention_does_not_prune_another_profiles_snapshots()
    {
        let SnapshotFixture { root, saves: _saves, policy } = snapshot_fixture("profiles", 1);
        let other = snapshot_saves(&root, "other", &policy, "test")
            .fixture("snapshot")
            .fixture("a snapshot");
        std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS)); // flakiness: allow: the sleep makes the snapshot's modification time differ; the assertion reads that timestamp
        snapshot_saves(&root, "p", &policy, "test").fixture("snapshot").fixture("a snapshot");
        snapshot_saves(&root, "p", &policy, "test").fixture("snapshot").fixture("a snapshot");

        assert!(
            PathBuf::from(&other.directory).join("snapshot.json").is_file(),
            "profile `p` keeping one snapshot must not delete profile `other`'s only snapshot"
        );
        let own: Vec<_> = list_save_snapshots(&policy.backup_dir)
            .into_iter()
            .filter(|snapshot| snapshot.profile == "p")
            .collect();
        assert_eq!(own.len(), 1, "profile `p` is still pruned to its retention");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
