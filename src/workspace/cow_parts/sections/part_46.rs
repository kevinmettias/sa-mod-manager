
    #[test]
    fn fast_verification_accepts_a_touched_but_unchanged_environment()
    {
        let root = fixture();
        build_environment(&root, "p").expect("build");
        let path = environment_root(&root, "p").join("data").join("mod.dat");
        let file = fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .expect("open overlay");
        file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(SAMPLE_MTIME_SKEW_SECS))
            .expect("touch overlay");
        let report = verify_environment_fast(&root, "p").expect("fast verify");
        assert!(report.ok, "changed: {:?}", report.changed);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
