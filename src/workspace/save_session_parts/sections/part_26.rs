
    #[test]
    fn a_fresh_empty_lock_is_not_treated_as_stale()
    {
        let SessionFixture { root, live: _live } = fixture();
        let state = state_directory(&root);
        fs::create_dir_all(&state).expect("state dir");
        let path = state.join("save.lock");
        fs::write(&path, "").expect("empty lock");
        let error = match SaveSessionLock::acquire(&root, "new")
        {
            Ok(_) => panic!("a fresh empty record has no owner and must fail closed"),
            Err(error) => error,
        };
        assert!(format!("{error}").contains("active"), "{error}");

        fs::File::options()
            .write(true)
            .open(&path)
            .expect("open lock")
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(SAMPLE_MTIME_AGE_SECS))
            .expect("age lock");
        let lock = SaveSessionLock::acquire(&root, "new")
            .expect("an old empty lock is stale");
        drop(lock);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
