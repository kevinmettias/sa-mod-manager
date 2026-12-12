
    #[test]
    fn root_locks_block_overlapping_roots_across_game_roots()
    {
        let base = std::env::temp_dir().join(format!(
            "sa-mod-manager-root-locks-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let live = base.join("live");
        fs::create_dir_all(&live).fixture("live");
        fs::write(live.join("GTASAsf1.b"), b"pre").fixture("save");
        let root_a = base.join("a");
        let root_b = base.join("b");
        fs::create_dir_all(&root_a).fixture("a");
        fs::create_dir_all(&root_b).fixture("b");
        let lock_dir = base.join("locks");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        // A live session in game root A owns the root.
        let prepared = session_record(&root_a, "s1", &live, "prepared");
        write_session(&root_a, &prepared).fixture("journal");
        let locks_a = SaveRootLocks::acquire(&lock_dir, &root_a, "s1", &roots)
            .fixture("lock a");
        locks_a.keep();
        let error = SaveRootLocks::acquire(&lock_dir, &root_b, "s2", &roots)
            .expect_err("overlap must be refused");
        let message = format!("{error}");
        assert!(
            message.contains("in use") || message.contains("overlaps"),
            "{message}"
        );
        assert!(message.contains("s1"));

        // Finalizing A's session makes the lock stale; B may then proceed.
        let finalized = session_record(&root_a, "s1", &live, "finalized");
        write_session(&root_a, &finalized).fixture("finalize");
        let locks_b = SaveRootLocks::acquire(&lock_dir, &root_b, "s2", &roots)
            .fixture("stale lock cleared");
        locks_b.keep();
        fs::remove_dir_all(&base).fixture("remove fixture");
    }
