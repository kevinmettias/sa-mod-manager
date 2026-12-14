    #[test]
    fn a_launch_prepares_an_environment_never_built_or_gone_stale()
    {
        // The UI's Play builds an environment never built and rebuilds a
        // stale one before launching. `launch-active` (Steam's "Last
        // profile") launched without either: a never-built environment was
        // refused as one that "does not verify: no file details", and a
        // profile changed since its build stayed unplayable from Steam.
        let root = fixture();
        let refused = launch_environment(&root, "p", LaunchWait::Detach)
            .expect_err("a never-built environment is not launched")
            .to_string();
        assert!(refused.contains("not built"), "{refused}");

        let prepared = prepare_environment_for_launch(&root, "p").fixture("prepare");
        assert!(prepared.is_some(), "a never-built environment is built");
        assert!(environment_status(&root, "p").fixture("status").built);
        assert!(prepare_environment_for_launch(&root, "p").fixture("prepare").is_none(), "a current one is launched as it is");

        let path = state_directory(&root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).fixture("read profile");
        profile.mods.first_mut().fixture("a member").enabled = false;
        write_profile_json(&root, &profile).fixture("change the profile");
        assert!(environment_status(&root, "p").fixture("status").stale);
        assert!(prepare_environment_for_launch(&root, "p").fixture("prepare").is_some(), "a stale one is rebuilt");
        assert!(!environment_status(&root, "p").fixture("status").stale);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
