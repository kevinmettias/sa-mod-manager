
    #[cfg(windows)]
    #[test]
    fn launches_a_verified_environment()
    {
        let root = fixture();
        let command = std::env::var_os("COMSPEC")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32\cmd.exe"));
        fs::copy(&command, root.join("gta_sa.exe")).fixture("copy cmd.exe fixture");
        let profile_path = state_directory(&root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&profile_path).fixture("read profile");
        profile.launch_executable = Some("gta_sa.exe".to_string());
        profile.launch_args = vec!["/c".to_string(), "exit 0".to_string()];
        write_profile_json(&root, &profile).fixture("rewrite profile");
        build_environment(&root, "p").fixture("build");
        let report = launch_environment(&root, "p", LaunchWait::Wait).fixture("launch");
        assert_eq!(report.exit_code, Some(0));
        assert!(report.pid > 0);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn no_environment_is_built_from_a_game_folder_a_run_has_modded()
    {
        // An environment copies the game folder as its vanilla base. A run
        // not cleaned up yet has its mod files there, so the environment
        // carried another run's mods it was never configured with, and kept
        // them after that run's cleanup restored the game folder.
        let root = fixture();
        let journals = state_directory(&root).join("journals");
        fs::create_dir_all(&journals).fixture("create journals");
        let apply_run = |name: &str| {
            let journal = journals.join(name);
            fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
            crate::planning::record_deploy_event(&root, "prepared", "other", &journal).fixture("record prepare");
            return journal;
        };
        let clean_up = |journal: &Path| {
            crate::planning::record_deploy_event(&root, "rolled-back", "", journal).fixture("record cleanup");
        };

        let first = apply_run("run-other-1.journal");
        let built = build_environment(&root, "p");
        assert!(built.is_err(), "no build over an applied run");
        assert!(!environment_status(&root, "p").fixture("status").built);
        clean_up(&first);
        build_environment(&root, "p").fixture("build once the run is cleaned up");

        let second = apply_run("run-other-2.journal");
        let rebuilt = rebuild_environment(&root, "p");
        assert!(rebuilt.is_err(), "no rebuild over an applied run");
        assert!(
            environment_status(&root, "p").fixture("status").built,
            "the refused rebuild leaves the existing environment in place"
        );
        clean_up(&second);
        rebuild_environment(&root, "p").fixture("rebuild once the run is cleaned up");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
