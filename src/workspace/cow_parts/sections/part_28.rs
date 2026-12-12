
    #[test]
    fn verify_reports_an_edited_overlay()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        fs::write(environment_root(&root, "p").join("data").join("mod.dat"), b"tampered")
            .fixture("tamper");
        let verify = verify_environment(&root, "p").fixture("verify");
        assert!(!verify.ok);
        assert!(verify.changed.contains(&"data/mod.dat".to_string()));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
