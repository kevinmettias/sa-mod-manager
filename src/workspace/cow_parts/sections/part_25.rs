
    #[test]
    fn an_environment_carries_the_profiles_line_patches()
    {
        // A run applies the profile's line patches after every mod copy. The
        // environment build never did, so playing through the environment
        // ran the unpatched files.
        let root = fixture();
        let path = state_directory(&root).join("profiles").join("p.json");
        let mut profile = read_profile_json(&path).expect("read profile");
        profile.extra.insert(
            "patches".to_string(),
            serde_json::json!({
                "data/base.dat": [{"op": "replace-line", "match": "base", "line": "patched"}],
                "data/mod.dat": [{"op": "replace-line", "match": "modded", "line": "patched mod"}],
            }),
        );
        write_profile_json(&root, &profile).expect("write profile");

        build_environment(&root, "p").expect("build");

        let environment = environment_root(&root, "p");
        assert_eq!(
            fs::read_to_string(environment.join("data").join("base.dat")).expect("read base"),
            "patched",
            "a patched base file"
        );
        assert_eq!(
            fs::read_to_string(environment.join("data").join("mod.dat")).expect("read mod"),
            "patched mod",
            "a patched mod file"
        );
        assert_eq!(
            fs::read_to_string(root.join("data").join("base.dat")).expect("read game base"),
            "base",
            "the game's own file is untouched"
        );
        assert!(verify_environment_fast(&root, "p").expect("verify").ok, "the patched files verify");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
