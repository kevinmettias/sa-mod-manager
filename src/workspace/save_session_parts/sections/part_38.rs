
    #[test]
    fn sessions_record_the_configuration_hash()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        let profile_path = profiles.join("p.json");
        fs::write(
            &profile_path,
            r#"{"version":1,"name":"p","mods":[]}"#,
        )
        .fixture("write profile");
        let roots = [SaveRootSource {
            label: "saves",
            path: &live,
        }];
        let first = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("first");
        let first_hash = first.revisions.configuration.clone().fixture("hash");
        end_save_session(&root, Some(&first.session_id), LiveSaves::Restore).fixture("end");

        fs::write(
            &profile_path,
            r#"{"version":1,"name":"p","mods":[],"note":"changed"}"#,
        )
        .fixture("change profile");
        let second = begin_save_session(BeginSaveSession {
            game_root: &root,
            save_set: "main",
            revision: None,
            profile: "p",
            adapter: None,
            backend: "environment",
            roots: &roots,
            accept_external: false,
            allow_cloud: true,
        })
        .fixture("second");
        let second_hash = second.revisions.configuration.clone().fixture("hash");
        assert_ne!(first_hash, second_hash);
        end_save_session(&root, Some(&second.session_id), LiveSaves::Restore).fixture("end second");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
