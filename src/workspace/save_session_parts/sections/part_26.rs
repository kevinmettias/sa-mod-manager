
    #[test]
    fn a_fresh_empty_lock_is_not_treated_as_stale()
    {
        let SessionFixture { root, live: _live } = fixture();
        let state = state_directory(&root);
        fs::create_dir_all(&state).fixture("state dir");
        let path = state.join("save.lock");
        fs::write(&path, "").fixture("empty lock");
        let error = match SaveSessionLock::acquire(&root, "new")
        {
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            Ok(_) => panic!("a fresh empty record has no owner and must fail closed"),
            Err(error) => error,
        };
        assert!(format!("{error}").contains("active"), "{error}");

        fs::File::options()
            .write(true)
            .open(&path)
            .fixture("open lock")
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(SAMPLE_MTIME_AGE_SECS))
            .fixture("age lock");
        let lock = SaveSessionLock::acquire(&root, "new")
            .fixture("an old empty lock is stale");
        drop(lock);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
