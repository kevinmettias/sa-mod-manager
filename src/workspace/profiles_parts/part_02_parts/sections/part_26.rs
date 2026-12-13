
    #[test]
    fn deleting_or_renaming_a_profile_retires_its_environment()
    {
        // An environment is a full copy of the game (18 GB on a modded San
        // Andreas). Deleting or renaming its profile left it in deployments/
        // under the old name, where nothing reaches it again: gc does not,
        // and the environment views list only profiles that exist.
        let game_root = test_root("profile_environment_retire");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let environment_of = |profile: &str| {
            return state_directory(&game_root).join("deployments").join(profile);
        };
        for profile in deleting_or_renaming_a_profile_retires_its_environment_cases()
        {
            create_profile(&game_root, profile).fixture("create profile");
            crate::workspace::build_environment(&game_root, profile).fixture("build environment");
            assert!(environment_of(profile).join("root").is_dir(), "{profile} has an environment");
        }

        delete_profile(&game_root, "racing").fixture("delete profile");
        rename_profile(
            &game_root,
            ProfileRenameRequest {
                old_name: "touring",
                new_name: "cruising",
            },
        )
        .fixture("rename profile");

        assert!(!environment_of("racing").exists(), "the deleted profile's environment is retired");
        assert!(!environment_of("touring").exists(), "the renamed profile's old environment is retired");
        let trash = state_directory(&game_root).join("trash");
        assert!(trash.is_dir(), "both stay recoverable in the trash");
        remove_test_profile(&game_root);
    }


    /// Cases for `deleting_or_renaming_a_profile_retires_its_environment`, declared apart from the logic that reads them.
    fn deleting_or_renaming_a_profile_retires_its_environment_cases() -> Vec<&'static str>
    {
        return vec!["racing", "touring"];
    }