
    #[test]
    fn restoring_the_oldest_snapshot_at_full_retention_restores_it()
    {
        let SnapshotFixture { root, saves, policy } = snapshot_fixture("restore-oldest", SAMPLE_COUNT);
        let oldest = snapshot_saves(&root, "p", &policy, "test")
            .fixture("snapshot")
            .fixture("a snapshot");
        std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS)); // flakiness: allow: the sleep makes the snapshot's modification time differ; the assertion reads that timestamp
        fs::write(saves.join("GTASAsf1.b"), b"two").fixture("write save");
        snapshot_saves(&root, "p", &policy, "test").fixture("snapshot").fixture("a snapshot");
        fs::write(saves.join("GTASAsf1.b"), b"live").fixture("write save");

        // The pre-restore safety snapshot takes retention past its limit; the
        // snapshot being restored must not be the one pruned to make room.
        let restored = restore_save_snapshot(&root, &policy, &oldest.id, ForceMode::Forced)
            .fixture("restore the oldest snapshot");
        assert_eq!(restored.restored, 1, "the snapshot's file is restored");
        assert_eq!(
            fs::read(saves.join("GTASAsf1.b")).fixture("read restored save"),
            b"one"
        );
        assert!(
            PathBuf::from(&oldest.directory).join("snapshot.json").is_file(),
            "the snapshot the user restored from still exists"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
