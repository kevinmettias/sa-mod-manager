    /// The two files the retargeted split-root package carries.
    const SAMPLE_SPLIT_RETARGET_FILES: [(&str, &[u8]); 2] =
        [("CLEO/spawner.cs", b"script"), ("models/car.dff", b"model")];

    #[test]
    fn a_split_roots_switch_carries_to_its_parts_when_the_root_was_also_retargeted()
    {
        // The switch of a root that a re-import splits carries to its parts.
        // When the profile had also retargeted that root, the setting stays
        // where it is (a retarget does not carry), so nothing was removed and
        // the profile was not written back: the parts' carried switch was
        // lost, and the models deployed again.
        let root = test_root("split_root_retargeted_setting");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("carpack");
        for (path, body) in SAMPLE_SPLIT_RETARGET_FILES
        {
            let file = package.join(path);
            fs::create_dir_all(file.parent().fixture("parent")).fixture("create fixture");
            fs::write(&file, body).fixture("write fixture");
        }
        let state = state_directory(&game_root);
        let config_path = state.join("mods").join("carpack").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("parent")).fixture("create fixture");
        fs::write(
            &config_path,
            serde_json::json!({
                "version": 1,
                "id": "carpack",
                "package": package,
                "enabled": true,
                "install_roots": [
                    {"source": ".", "target": "modloader/100_carpack", "kind": "modloader", "enabled": true, "optional": false},
                    {"source": "CLEO", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}
                ],
                "generated_roots": [
                    {"source": ".", "target": "modloader/100_carpack", "kind": "modloader"},
                    {"source": "CLEO", "target": "CLEO", "kind": "cleo"}
                ]
            })
            .to_string(),
        )
        .fixture("write the earlier config");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1,
                "name": "p",
                // literal: allow: the fixture value is the specimen under judgment
                "mods": [{"id": "carpack", "enabled": true, "load_order": 100, "config": config_path,
                          "root_overrides": {".": {"enabled": false, "target": "modloader/custom"}}}]
            })
            .to_string(),
        )
        .fixture("write profile");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep)
            .fixture("re-import");

        let profile = read_profile_json(&state.join("profiles").join("p.json")).fixture("read profile");
        let overrides = &profile.mods[0].root_overrides;
        assert_eq!(
            ProfileRootOverride::for_root(overrides, "models").and_then(|over| over.enabled),
            Some(false),
            "the part stays switched off in this profile: {overrides:?}"
        );
        assert!(ProfileRootOverride::for_root(overrides, "CLEO").is_none(), "a root of its own is untouched");
        assert!(
            ProfileRootOverride::for_root(overrides, ".").is_some_and(|over| over.target.is_some()),
            "the retarget stays with the root it named: {overrides:?}"
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
