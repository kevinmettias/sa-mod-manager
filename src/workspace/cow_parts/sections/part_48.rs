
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
