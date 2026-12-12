
    #[test]
    fn warns_when_a_set_was_last_used_with_another_game_version()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let version_dir = state_directory(&root).join("game");
        fs::create_dir_all(&version_dir).fixture("version dir");
        let write_version = |variant: &str, executable: &str| {
            fs::write(
                version_dir.join("version.json"),
                format!(
                    r#"{{"version":1,"adapter":"gta-sa","variant":"{variant}","display":"{variant}","exe_fingerprint":"{executable}","detected_unix":1,"generation":1,"evidence":[]}}"#
                ),
            )
            .fixture("write version");
        };
        write_version("gta-sa-us-1.0", "aaa");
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

        let same =
            preflight_save_session(SessionPreflight {
        game_root: &root,
        save_set: "main",
        revision: None,
        roots: &roots,
        profile: None,
    }).fixture("preflight");
        assert!(same.warnings.is_empty());

        write_version("gta-sa-steam-3.0", "bbb");
        let changed =
            preflight_save_session(SessionPreflight {
        game_root: &root,
        save_set: "main",
        revision: None,
        roots: &roots,
        profile: None,
    }).fixture("preflight");
        assert!(changed.warnings.iter().any(|warning| warning.contains("game variant")));
        assert!(changed.warnings.iter().any(|warning| warning.contains("executable")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
