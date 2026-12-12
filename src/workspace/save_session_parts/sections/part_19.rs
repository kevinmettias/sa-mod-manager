
    #[test]
    fn warns_when_the_same_profile_changed_its_mod_configuration()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        let write_profile = |body: &str| {
            fs::write(profiles.join("p.json"), body).fixture("profile");
        };
        write_profile(r#"{"version":1,"name":"p","mods":[]}"#);
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let session = begin_save_session(BeginSaveSession {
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
        .fixture("begin");
        end_save_session(&root, Some(&session.session_id), LiveSaves::Restore).fixture("end");

        let unchanged = preflight_save_session(SessionPreflight {
        game_root: &root,
        save_set: "main",
        revision: None,
        roots: &roots,
        profile: Some("p"),
    })
            .fixture("preflight");
        assert!(
            unchanged
                .warnings
                .iter()
                .all(|warning| !warning.contains("mod configuration"))
        );

        write_profile(r#"{"version":1,"name":"p","mods":[],"launch_args":["-x"]}"#);
        let changed = preflight_save_session(SessionPreflight {
        game_root: &root,
        save_set: "main",
        revision: None,
        roots: &roots,
        profile: Some("p"),
    })
            .fixture("preflight");
        assert!(
            changed
                .warnings
                .iter()
                .any(|warning| warning.contains("mod configuration")),
            "a changed profile configuration is reported"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
