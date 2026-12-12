    #[test]
    fn a_drifted_environment_is_not_rebuilt_after_an_update()
    {
        // An environment that no longer matches its manifest holds changes
        // made inside it. A redeploy after an update says so and leaves it to
        // an explicit rebuild; once that branch went into a helper it only
        // noted the refusal and rebuilt the environment anyway.
        let UpdateFixture { root, v1, .. } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
        .fixture("import v1");
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(profiles.join("default.json"), r#"{"version":1,"name":"default","mods":[]}"#)
            .fixture("write profile");
        let config = state_directory(&game).join("mods").join("m").join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game, "default", &config).fixture("add to profile");
        let built = crate::workspace::build_environment(&game, "default").fixture("build");
        let deployed = collect_files_recursive(Path::new(&built.environment_root))
            .fixture("list the environment")
            .into_iter()
            .find(|file| file.file_name().is_some_and(|name| name == "Mod.asi"))
            .fixture("the mod is deployed");
        fs::write(&deployed, "edited in the environment").fixture("change the environment");
        let applied: BTreeSet<String> = ["m".to_string()].into_iter().collect();
        let mut notes = Vec::new();

        let rebuilt = redeploy_active_environment(&game, &applied, &mut notes);

        assert!(rebuilt.is_none(), "a drifted environment is not rebuilt: {notes:?}");
        assert_eq!(fs::read_to_string(&deployed).fixture("read"), "edited in the environment");
        assert!(notes.iter().any(|note| note.contains("does not verify")), "{notes:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
