    /// The zip entries the Mac-zipped fixture writes.
    const SAMPLE_MAC_RESOURCE_FILES: [(&str, &[u8]); 5] = [
        ("CLEO/speed.cs", b"script"),
        ("models/car.dff", b"dff"),
        ("models/.DS_Store", b"finder"),
        ("__MACOSX/CLEO/._speed.cs", b"\x00\x05\x16\x07fork"),
        ("__MACOSX/models/._car.dff", b"\x00\x05\x16\x07fork"),
    ];

    #[test]
    fn an_archive_zipped_on_a_mac_installs_none_of_its_resource_forks()
    {
        // Finder's Compress adds `__MACOSX/` with an AppleDouble `._name` for
        // every file. The planner read `__MACOSX/CLEO` as a second CLEO root,
        // so `._speed.cs`, a resource fork, was deployed into CLEO/ where CLEO
        // loads every `.cs` as a script; whole-package roots carried the rest.
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in SAMPLE_MAC_RESOURCE_FILES
        {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .fixture("start entry");
            zip.write_all(bytes).fixture("write entry");
        }
        let root = test_root("mac_resource_forks");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("speedo.zip");
        fs::write(&package, zip.finish().fixture("finish zip").into_inner()).fixture("write package");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep)
            .fixture("import");

        let config = read_mod_config_json(
            &state_directory(&game_root).join("mods").join("speedo").join("mod.json"),
        )
        .fixture("read config");
        let sources: Vec<&str> = config.install_roots.iter().map(|root| root.source.as_str()).collect();
        assert!(
            sources.iter().any(|source| source.eq_ignore_ascii_case("CLEO")),
            "the real script still installs: {sources:?}"
        );
        assert!(
            !sources.iter().any(|source| source.to_ascii_lowercase().contains("__macosx")),
            "no root installs the resource forks: {sources:?}"
        );
        let source = state_directory(&game_root).join("library").join("speedo").join("source");
        assert!(source.join("CLEO").join("speed.cs").is_file());
        assert!(!source.join("__MACOSX").exists(), "the library keeps no resource forks");
        assert!(!source.join("models").join(".DS_Store").exists(), "nor Finder's folder metadata");
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mac_zipped_package_holding_an_archive_imports()
    {
        // Finder writes a resource fork for every file, the inner archive's
        // included: `__MACOSX/._inner.zip` is AppleDouble data with a .zip
        // name. Nested extraction unpacks every archive in the package, so it
        // tried to unpack that fork and the import failed.
        use std::io::Write;
        let zip_bytes = |entries: &[(&str, &[u8])]| -> Vec<u8> {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (name, bytes) in entries
            {
                zip.start_file(*name, zip::write::SimpleFileOptions::default())
                    .fixture("start entry");
                zip.write_all(bytes).fixture("write entry");
            }
            return zip.finish().fixture("finish zip").into_inner();
        };
        let inner = zip_bytes(&[("CLEO/speed.cs", b"script")]);
        let root = test_root("mac_nested_fork");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("speedo.zip");
        fs::write(
            &package,
            zip_bytes(&[
                ("inner.zip", &inner),
                ("__MACOSX/._inner.zip", b"\x00\x05\x16\x07 Mac OS X        resource fork"),
            ]),
        )
        .fixture("write package");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep)
            .fixture("a Mac-zipped package holding an archive imports");

        let source = state_directory(&game_root).join("library").join("speedo").join("source");
        assert!(source.join("CLEO").join("speed.cs").is_file(), "the inner archive's content is there");
        assert!(!source.join("__MACOSX").exists());
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    /// The two files the split-root package carries.
    const SAMPLE_PROFILE_SWITCH_FILES: [(&str, &[u8]); 2] =
        [("CLEO/spawner.cs", b"script"), ("models/car.dff", b"model")];

    #[test]
    fn a_profiles_switch_for_a_split_root_carries_to_its_parts()
    {
        // A car pack imported before the planner split a whole-package root
        // around a separately routed folder had a `.` root; a profile switched
        // it off. A re-import plans `models` beside `CLEO` instead, so the
        // profile's setting named a root the mod no longer has and the models
        // were deployed again.
        let root = test_root("split_root_profile_setting");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("carpack");
        for (path, body) in SAMPLE_PROFILE_SWITCH_FILES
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
                          "root_overrides": {".": false}}]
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
        assert!(ProfileRootOverride::for_root(overrides, ".").is_none(), "the setting moved: {overrides:?}");
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
