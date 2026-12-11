
    #[test]
    fn sessions_record_the_configuration_hash()
    {
        let SessionFixture { root, live } = fixture();
        make_set(&root, &live);
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).expect("profiles");
        let profile_path = profiles.join("p.json");
        fs::write(
            &profile_path,
            r#"{"version":1,"name":"p","mods":[]}"#,
        )
        .expect("write profile");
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
        .expect("first");
        let first_hash = first.revisions.configuration.clone().expect("hash");
        end_save_session(&root, Some(&first.session_id), LiveSaves::Restore).expect("end");

        fs::write(
            &profile_path,
            r#"{"version":1,"name":"p","mods":[],"note":"changed"}"#,
        )
        .expect("change profile");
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
        .expect("second");
        let second_hash = second.revisions.configuration.clone().expect("hash");
        assert_ne!(first_hash, second_hash);
        end_save_session(&root, Some(&second.session_id), LiveSaves::Restore).expect("end second");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
