
    #[test]
    fn status_detects_a_profile_changed_since_the_build()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        assert!(!environment_status(&root, "p").fixture("status").stale);
        let path = state_directory(&root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).fixture("read profile");
        profile.mods[0].load_order = SAMPLE_SECOND_LOAD_ORDER;
        write_profile_json(&root, &profile).fixture("write profile");
        let status = environment_status(&root, "p").fixture("status");
        assert!(status.stale);
        let error = launch_environment(&root, "p", LaunchWait::Detach).expect_err("stale launch");
        assert!(format!("{error}").contains("stale"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
