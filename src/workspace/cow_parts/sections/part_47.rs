
    #[test]
    fn fast_verification_hashes_a_same_size_change_when_the_mtime_moved()
    {
        let root = fixture();
        build_environment(&root, "p").expect("build");
        let path = environment_root(&root, "p").join("data").join("mod.dat");
        let mut tampered = fs::read(&path).expect("read overlay");
        tampered[0] ^= SAMPLE_TAMPER_XOR;
        fs::write(&path, &tampered).expect("tamper same size");
        let file = fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .expect("open overlay");
        file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(SAMPLE_MTIME_SKEW_SECS))
            .expect("touch overlay");
        let report = verify_environment_fast(&root, "p").expect("fast verify");
        assert!(!report.ok);
        assert!(report.changed.iter().any(|entry| entry == "data/mod.dat"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
