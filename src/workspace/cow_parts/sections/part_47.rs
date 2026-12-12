
    #[test]
    fn fast_verification_hashes_a_same_size_change_when_the_mtime_moved()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let path = environment_root(&root, "p").join("data").join("mod.dat");
        let mut tampered = fs::read(&path).fixture("read overlay");
        tampered[0] ^= SAMPLE_TAMPER_XOR;
        fs::write(&path, &tampered).fixture("tamper same size");
        let file = fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .fixture("open overlay");
        file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(SAMPLE_MTIME_SKEW_SECS))
            .fixture("touch overlay");
        let report = verify_environment_fast(&root, "p").fixture("fast verify");
        assert!(!report.ok);
        assert!(report.changed.iter().any(|entry| entry == "data/mod.dat"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
