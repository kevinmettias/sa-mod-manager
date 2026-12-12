
    #[test]
    fn launch_refuses_a_tampered_environment()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        fs::write(environment_root(&root, "p").join("data").join("mod.dat"), b"tampered")
            .fixture("tamper");
        let error = launch_environment(&root, "p", LaunchWait::Detach).expect_err("tampered launch");
        assert!(format!("{error}").contains("does not verify"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
