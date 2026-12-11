
    #[test]
    fn status_detects_a_profile_changed_since_the_build()
    {
        let root = fixture();
        build_environment(&root, "p").expect("build");
        assert!(!environment_status(&root, "p").expect("status").stale);
        let path = state_directory(&root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).expect("read profile");
        profile.mods[0].load_order = SAMPLE_SECOND_LOAD_ORDER;
        write_profile_json(&root, &profile).expect("write profile");
        let status = environment_status(&root, "p").expect("status");
        assert!(status.stale);
        let error = launch_environment(&root, "p", LaunchWait::Detach).expect_err("stale launch");
        assert!(format!("{error}").contains("stale"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
