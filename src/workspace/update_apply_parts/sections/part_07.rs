
    /// Two imported mods, each with a confirmed manual update to 2.0 and no
    /// local archive, so applying must fail on the download.
    fn two_mods_with_pending_updates() -> (PathBuf, PathBuf)
    {
        let (root, v1, _v2) = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        for id in ["a", "b"]
        {
            import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some(id),
        })
                .fixture("import");
            set_mod_release_version(&game, id, Some("1.0"), Some("numeric"))
                .fixture("release version");
            let source = ModUpdateSource {
                kind: "manual".to_string(),
                manual_latest_version: Some("2.0".to_string()),
                confirmed: true,
                ..Default::default()
            };
            set_mod_update_source(&game, id, Some(&source)).fixture("source");
        }
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .fixture("profile");
        return (root, game);
    }
