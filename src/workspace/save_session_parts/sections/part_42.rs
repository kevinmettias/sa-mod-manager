
    #[test]
    fn a_configured_launcher_is_refused_for_a_managed_session()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        fs::write(
            profiles.join("p.json"),
            r#"{"version":1,"name":"p","mods":[],"launch_executable":"PlayGTAIV.exe"}"#,
        )
        .fixture("profile");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let error = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: Some("gta-sa"),
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .expect_err("launcher must be refused");
        assert!(format!("{error}").contains("launcher"));
        // No session journal or lock was left behind.
        assert!(active_session(&root).is_none());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
